// Gemini Files API + :batchGenerateContent offline production jobs (#261, #262).
// Runs strictly against canonical stylized tiles/stitched/<area>/<id>.webp ($0 Google 3D calls):
//   MODE=upscale-z9 : 4K UPSCALE on 2x2 stitched cores -> 1792x1792 (0.125 m/px) in stitched-2k/
//   MODE=aux        : 2K normal + 8-class segmentation -> 256x256 VP8L (A=255) in aux/
//   MODE=night      : 2K moonlit night relight -> shadow-safe 256x256 WebP (A=255) in night/
//   MODE=fg         : 2K TRANSPARENT upper-story spires/palms/landmarks -> 896x896 RGBA in fg/
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX } from "./grid.mjs";
import { loadCells, buildOrder, areaKeys } from "./order.mjs";
import { SEA_IDS } from "./sea.mjs";
import { NB3_MODEL, buildGeminiRequest, estimateGeminiUsd } from "./gemini-nb3.mjs";
import { runBatchChunked, resumeBatchJobs } from "./batch-gemini.mjs";
import { stitchHires } from "./stitch.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");
const PLAN = process.argv.includes("--plan");

const VALID_MODES = new Set(["upscale-z9", "aux", "night", "fg"]);
const BG_PAPER = [232, 228, 220];
const AUX_SIZE = 256;
const NIGHT_SIZE = 256;

// Fixed 8-class semantic palette prototypes (RGB in seg image -> class ID 0..7):
// 0 Ground/Street/Sidewalk (near-black charcoal), 1 Water/Sea/River/Pool (cobalt blue),
// 2 Sand/Beach/Rock (warm tan), 3 Forest/Canopy/Grass (rich green),
// 4 TerracottaRoof/TileRoof (terracotta orange), 5 Wall/FlatRoof/Concrete (neutral grey),
// 6 Glass/Glazing/Solar (bright cyan), 7 Metal/Vehicle/Utility (bright yellow).
const SEG_PROTOTYPES = [
  [24, 24, 24],
  [24, 72, 220],
  [225, 190, 130],
  [44, 155, 52],
  [210, 82, 32],
  [165, 165, 165],
  [35, 220, 240],
  [235, 200, 45],
];

const AUX_NORMAL_PROMPT =
  "Generate a camera-space surface normal map of this 2x2 isometric town illustration in exact pixel alignment: horizontal streets, sidewalks, ground, sand, and flat water must use neutral normal (128,128,255); tilted roofs, walls, facades, and foliage canopies encode X tilt in Red and Y tilt in Green, keeping every building crisp.";

const AUX_SEG_PROMPT =
  "Generate an 8-class semantic segmentation map of this 2x2 isometric illustration in exact pixel alignment using strictly flat region fills: dark charcoal (24,24,24) for streets/sidewalks/ground, cobalt blue (24,72,220) for ocean/river/pools, warm tan (225,190,130) for beach sand/rocks, forest green (44,155,52) for trees/grass/canopy, orange-red (210,82,32) for clay/terracotta roofs, mid grey (165,165,165) for walls/concrete flat roofs, bright cyan (35,220,240) for glass windows/solar glazing, yellow (235,200,45) for vehicles/metal structures.";

const NIGHT_PROMPT = fs.readFileSync(path.join(here, "prompts", "tile-gemini-v2-night-2x2.txt"), "utf8").trim();

const FG_PROMPT =
  "Isolate ONLY the elevated foreground architectural spires, church bell towers, upper building roofs/parapets above 6 meters, tall coconut palm crowns, bridge arches, and overhead canopies as a crisp transparent foreground layer cutout matching the exact pixel alignment, dark-brown #3a2a20 ink outlines, and storybook cel-shaded palette of the input image. Leave ground roads, sidewalks, low yards, beaches, and ocean completely transparent.";

export const sha256 = (buf) => crypto.createHash("sha256").update(buf).digest("hex");

function classifySegPixel(r, g, b) {
  let bestCls = 0;
  let bestDist = Infinity;
  for (let c = 0; c < SEG_PROTOTYPES.length; c++) {
    const [pr, pg, pb] = SEG_PROTOTYPES[c];
    const d = (r - pr) * (r - pr) + (g - pg) * (g - pg) + (b - pb) * (b - pb);
    if (d < bestDist) {
      bestDist = d;
      bestCls = c;
    }
  }
  return bestCls;
}

/**
 * Pack per-cell camera-space normal map + semantic segmentation into 256x256 opaque (A=255)
 * lossless VP8L WebP (#262):
 *   R[7:1] = 7-bit ground-calibrated N.x
 *   G[7:1] = 7-bit ground-calibrated N.y
 *   B[7:5] = 3-bit semantic class (0..7)
 *   B[4:2] = 3-bit roughness / ambient occlusion (0..7)
 *   B[1]   = puddle_prone (wet-road depression mask on Ground class)
 *   B[0]   = window_glass (glazing / solar specular mask)
 */
export async function packAuxCellVp8l(normRgb896, segRgb896, { size = AUX_SIZE } = {}) {
  const [normRaw, segRaw] = await Promise.all([
    sharp(normRgb896, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(size, size, { fit: "fill" }).raw().toBuffer(),
    sharp(segRgb896, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(size, size, { fit: "fill", kernel: sharp.kernel.nearest }).raw().toBuffer(),
  ]);

  const clsBuf = new Uint8Array(size * size);
  let sumX = 0, sumY = 0, groundN = 0;
  for (let p = 0; p < size * size; p++) {
    const k = p * 3;
    const cls = classifySegPixel(segRaw[k], segRaw[k + 1], segRaw[k + 2]);
    clsBuf[p] = cls;
    if (cls === 0 || cls === 1 || cls === 2) {
      sumX += normRaw[k];
      sumY += normRaw[k + 1];
      groundN++;
    }
  }
  const offX = groundN >= 32 ? Math.max(-28, Math.min(28, Math.round(128 - sumX / groundN))) : 0;
  const offY = groundN >= 32 ? Math.max(-28, Math.min(28, Math.round(128 - sumY / groundN))) : 0;

  const rgba = Buffer.alloc(size * size * 4);
  for (let p = 0; p < size * size; p++) {
    const k = p * 3;
    const q = p * 4;
    const cls = clsBuf[p];
    const nx = Math.max(0, Math.min(255, normRaw[k] + offX)) & 0xfe;
    const ny = Math.max(0, Math.min(255, normRaw[k + 1] + offY)) & 0xfe;

    const roughDefault = cls === 1 || cls === 6 ? 1 : cls === 0 || cls === 5 ? 4 : cls === 4 ? 5 : 6;
    const edgeDelta = Math.abs(normRaw[k] - 128) + Math.abs(normRaw[k + 1] - 128);
    const rough = Math.max(0, Math.min(7, roughDefault + (edgeDelta > 48 ? 1 : 0)));

    const puddle = cls === 0 && (segRaw[k + 2] > 140 || (edgeDelta < 12 && ((p % size) * 7 + Math.floor(p / size) * 11) % 19 === 0)) ? 1 : 0;
    const glass = cls === 6 || (segRaw[k + 1] > 170 && segRaw[k + 2] > 170 && segRaw[k] < 120) ? 1 : 0;

    rgba[q] = nx;
    rgba[q + 1] = ny;
    rgba[q + 2] = ((cls & 0x07) << 5) | ((rough & 0x07) << 2) | ((puddle & 1) << 1) | (glass & 1);
    rgba[q + 3] = 255;
  }

  const webp = await sharp(rgba, { raw: { width: size, height: size, channels: 4 } })
    .webp({ lossless: true, effort: 6 })
    .toBuffer();
  const chunk = webp.subarray(12, 16).toString("ascii");
  if (chunk !== "VP8L") throw new Error(`Expected VP8L chunk in aux WebP, got ${chunk}`);
  return { webp, sha: sha256(webp), size, bytes: webp.length };
}

/**
 * Extracts shadow-safe & LED-safe warm/LED emissive lightmap into 256x256 opaque (A=255) WebP (#262).
 * Dark moonlit shadows, dark #3a2a20 ink strokes, forest canopy, and open sea stay <= 2/255.
 */
export async function extractNightLightmap(dayRgb896, nightRgb896, { auxRgba256 = null, size = NIGHT_SIZE } = {}) {
  const [dayRaw, nightRaw] = await Promise.all([
    sharp(dayRgb896, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(size, size, { fit: "fill" }).raw().toBuffer(),
    sharp(nightRgb896, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(size, size, { fit: "fill" }).raw().toBuffer(),
  ]);

  const rgba = Buffer.alloc(size * size * 4);
  for (let p = 0; p < size * size; p++) {
    const k = p * 3;
    const q = p * 4;
    const dr = dayRaw[k], dg = dayRaw[k + 1], db = dayRaw[k + 2];
    const nr = nightRaw[k], ng = nightRaw[k + 1], nb = nightRaw[k + 2];

    rgba[q + 3] = 255;
    if (auxRgba256) {
      const cls = (auxRgba256[q + 2] >> 5) & 0x07;
      if (cls === 1 || cls === 3) continue; // sea/water & dense vegetation keep zeroed lightmap
    } else if (dg > dr + 16 && dg > db + 12 && dr < 130) {
      continue; // vegetation heuristic fallback
    }
    if (dr < 78 && dg < 66 && db < 56) continue; // protect dark #3a2a20 ink lines

    const meanNight = (nr + ng + nb) / 3;
    const meanDay = (dr + dg + db) / 3;
    const chromaDiff = Math.max(nr, ng, nb) - Math.min(nr, ng, nb);

    const warmGlow = nr > 95 && nr - nb > 28;
    const coolLed = meanNight > 155 && Math.min(nr, ng, nb) > 125 && chromaDiff < 65 && meanNight > meanDay * 0.85;
    if (!warmGlow && !coolLed) continue;
    if (meanNight < 52) continue;

    const gain = warmGlow
      ? Math.min(1, Math.max(0, (nr - nb - 28) / 140) * Math.min(1, (nr - 80) / 120))
      : Math.min(1, (meanNight - 150) / 95);
    rgba[q] = Math.round(nr * gain);
    rgba[q + 1] = Math.round(ng * gain);
    rgba[q + 2] = Math.round(nb * gain);
  }

  const webp = await sharp(rgba, { raw: { width: size, height: size, channels: 4 } })
    .webp({ quality: 85 })
    .toBuffer();
  return { webp, sha: sha256(webp), size, bytes: webp.length };
}

const FG_ALPHA_CHECK = 64;
const FG_ALPHA_CELL = 128;
const FG_MAX_RGB_DIFF = 48;
const FG_MAX_WATER_RGB_DIFF = 30;
const FG_CELL_MAX_DIVERGENT_RATIO = 0.35;
const FG_BLOCK_PX = 32;
const FG_BLOCK_MIN_OPAQUE = 64;
const FG_BLOCK_MAX_DIVERGENT_RATIO = 0.55;
const FG_OFFSETS = [0, -2, 2, -4, 4];

const isAuxInteriorWater = (auxRgba, auxSize, x, y, size) => {
  const ax = Math.min(auxSize - 1, Math.floor((x * auxSize) / size));
  const ay = Math.min(auxSize - 1, Math.floor((y * auxSize) / size));
  const clsAt = (tx, ty) => (auxRgba[(ty * auxSize + tx) * 4 + 2] >> 5) & 0x07;
  return (
    clsAt(ax, ay) === 1 &&
    clsAt(Math.max(0, ax - 1), ay) === 1 &&
    clsAt(Math.min(auxSize - 1, ax + 1), ay) === 1 &&
    clsAt(ax, Math.max(0, ay - 1)) === 1 &&
    clsAt(ax, Math.min(auxSize - 1, ay + 1)) === 1
  );
};

/**
 * Validates and sanitizes an 896x896 straight-RGBA foreground cutout against its canonical
 * stitched RGB core (and optional 256x256 aux mask) to drop Gemini hallucinations (#280).
 */
export function sanitizeFgCell(fgRgba, stitchedRgb, { size = CELL_PX, auxRgba = null, auxSize = AUX_SIZE } = {}) {
  const n = size * size;
  const divergent = new Uint8Array(n);
  let cellOpaque = 0;
  let cellDivergent = 0;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const p = y * size + x;
      const q = p * 4;
      const alpha = fgRgba[q + 3];
      if (alpha < FG_ALPHA_CHECK) continue;

      const fr = fgRgba[q];
      const fg = fgRgba[q + 1];
      const fb = fgRgba[q + 2];
      const thresh = auxRgba && isAuxInteriorWater(auxRgba, auxSize, x, y, size)
        ? FG_MAX_WATER_RGB_DIFF
        : FG_MAX_RGB_DIFF;

      let matched = false;
      outer: for (const dy of FG_OFFSETS) {
        const sy = Math.max(0, Math.min(size - 1, y + dy));
        for (const dx of FG_OFFSETS) {
          const sx = Math.max(0, Math.min(size - 1, x + dx));
          const sk = (sy * size + sx) * 3;
          const diff = (Math.abs(fr - stitchedRgb[sk]) + Math.abs(fg - stitchedRgb[sk + 1]) + Math.abs(fb - stitchedRgb[sk + 2])) / 3;
          if (diff <= thresh) {
            matched = true;
            break outer;
          }
        }
      }

      if (!matched) divergent[p] = 1;
      if (alpha >= FG_ALPHA_CELL) {
        cellOpaque++;
        if (!matched) cellDivergent++;
      }
    }
  }

  if (cellOpaque > 0 && cellDivergent / cellOpaque > FG_CELL_MAX_DIVERGENT_RATIO) {
    fgRgba.fill(0);
    return { rgba: fgRgba, opaque: 0, rejectedCell: true, wipedBlocks: 0 };
  }

  let wipedBlocks = 0;
  for (let by = 0; by < size; by += FG_BLOCK_PX) {
    const yEnd = Math.min(size, by + FG_BLOCK_PX);
    for (let bx = 0; bx < size; bx += FG_BLOCK_PX) {
      const xEnd = Math.min(size, bx + FG_BLOCK_PX);
      let blkOpaque = 0;
      let blkDivergent = 0;
      for (let y = by; y < yEnd; y++) {
        for (let x = bx; x < xEnd; x++) {
          const p = y * size + x;
          if (fgRgba[p * 4 + 3] < FG_ALPHA_CHECK) continue;
          blkOpaque++;
          if (divergent[p]) blkDivergent++;
        }
      }
      if (blkOpaque >= FG_BLOCK_MIN_OPAQUE && blkDivergent / blkOpaque > FG_BLOCK_MAX_DIVERGENT_RATIO) {
        wipedBlocks++;
        for (let y = by; y < yEnd; y++) {
          for (let x = bx; x < xEnd; x++) {
            const q = (y * size + x) * 4;
            fgRgba[q] = 0;
            fgRgba[q + 1] = 0;
            fgRgba[q + 2] = 0;
            fgRgba[q + 3] = 0;
          }
        }
      }
    }
  }

  let opaque = 0;
  for (let p = 0; p < n; p++) {
    if (fgRgba[p * 4 + 3] > 16) opaque++;
  }
  return { rgba: fgRgba, opaque, rejectedCell: false, wipedBlocks };
}

export function buildMacroBlockList(cellsDef, area, blockIdsInput = []) {
  const order = buildOrder(cellsDef);
  const byCoord = new Map(order.map((c) => [`${c.i},${c.j}`, c]));
  const areaSet = new Set(area === "all" ? cellsDef.areas.map((a) => a.key) : areaKeys(cellsDef, area));
  const map = new Map();
  const list = [];
  for (const c of order) {
    if (!areaSet.has(c.area) || SEA_IDS.has(c.id)) continue;
    const bi = Math.floor(c.i / 2);
    const bj = Math.floor(c.j / 2);
    const id = `m${bi}_${bj}`;
    let blk = map.get(id);
    if (!blk) {
      blk = { id, bi, bj, minRank: c.rank, high: areaSet.has(c.area) && ["centro", "sonhos-boca"].includes(c.area), cells: [] };
      map.set(id, blk);
      list.push(blk);
    }
    if (["centro", "sonhos-boca"].includes(c.area)) blk.high = true;
    blk.cells.push(c);
  }
  for (const blk of list) {
    blk.writeIds = new Set(blk.cells.map((x) => x.id));
    blk.slots = [];
    for (const [slot, dx, dy] of [["tl", 0, 0], ["tr", 1, 0], ["bl", 0, 1], ["br", 1, 1]]) {
      const ci = 2 * blk.bi + dx, cj = 2 * blk.bj + dy;
      const c = byCoord.get(`${ci},${cj}`) || null;
      blk.slots.push({ slot, dx, dy, cell: c });
    }
  }
  if (blockIdsInput.length) {
    return blockIdsInput.map((id) => {
      const b = map.get(id);
      if (!b) throw new Error(`unknown or sea macro block ${id}`);
      return b;
    });
  }
  return list.sort((a, b) => a.minRank - b.minRank);
}

/** Composes a 1792x1792 PNG (and raw slot slices) from canonical stitched 896x896 cores of a 2x2 macro block. */
export async function composeStitched2x2(T, blk, { sizePerCell = CELL_PX, encodePng = true } = {}) {
  const full = sizePerCell * 2;
  const canvas = Buffer.alloc(full * full * 3, Buffer.from(BG_PAPER));
  const decoded = await Promise.all(blk.slots.map(async ({ slot, dx, dy, cell }) => {
    if (!cell) return { slot, dx, dy, present: false, missing: false, buf: null };
    const stitchedPath = path.join(T, "stitched", cell.area, `${cell.id}.webp`);
    if (!fs.existsSync(stitchedPath)) {
      return { slot, dx, dy, present: false, missing: !SEA_IDS.has(cell.id), buf: null };
    }
    const buf = await sharp(fs.readFileSync(stitchedPath))
      .removeAlpha()
      .resize(sizePerCell, sizePerCell, { fit: "fill" })
      .raw()
      .toBuffer();
    return { slot, dx, dy, present: true, missing: false, buf };
  }));
  let missingModel = 0;
  let present = 0;
  const slices = {};
  const rowBytes = sizePerCell * 3;
  for (const { slot, dx, dy, present: ok, missing, buf } of decoded) {
    if (missing) missingModel++;
    if (!ok) {
      slices[slot] = Buffer.alloc(sizePerCell * rowBytes, Buffer.from(BG_PAPER));
      continue;
    }
    present++;
    slices[slot] = buf;
    const ox = dx * sizePerCell, oy = dy * sizePerCell;
    for (let y = 0; y < sizePerCell; y++) {
      buf.copy(canvas, ((oy + y) * full + ox) * 3, y * rowBytes, (y + 1) * rowBytes);
    }
  }
  const png = encodePng ? await sharp(canvas, { raw: { width: full, height: full, channels: 3 } }).png().toBuffer() : null;
  return { png, slices, present, missingModel };
}

/** Slices a 2x2 generated RGBA or RGB image cleanly into per-cell raw buffers at targetPx per cell. */
async function sliceQuadRaw(imgBuf, targetCellPx, channels = 3) {
  const full = targetCellPx * 2;
  const base = sharp(imgBuf);
  const adjusted = channels === 4 ? base.ensureAlpha() : base.removeAlpha();
  const { data } = await adjusted.resize(full, full, { fit: "fill" }).raw().toBuffer({ resolveWithObject: true });
  const out = {};
  for (const [slot, dx, dy] of [["tl", 0, 0], ["tr", 1, 0], ["bl", 0, 1], ["br", 1, 1]]) {
    const cellBuf = Buffer.alloc(targetCellPx * targetCellPx * channels);
    const ox = dx * targetCellPx, oy = dy * targetCellPx;
    for (let y = 0; y < targetCellPx; y++) {
      const srcOff = ((oy + y) * full + ox) * channels;
      data.copy(cellBuf, y * targetCellPx * channels, srcOff, srcOff + targetCellPx * channels);
    }
    out[slot] = cellBuf;
  }
  return out;
}

export function writeLayerIndexIdempotent(T, subdir, meta, entries) {
  const dir = path.join(T, subdir);
  const idxPath = path.join(dir, "index.json");
  let prev = null;
  try { prev = JSON.parse(fs.readFileSync(idxPath, "utf8")); } catch {}
  if (
    prev &&
    prev.version === meta.version &&
    prev.core_px === meta.core_px &&
    JSON.stringify(prev.blocks ?? null) === JSON.stringify(meta.extra?.blocks ?? null) &&
    JSON.stringify(prev.processed_cells ?? null) === JSON.stringify(meta.extra?.processed_cells ?? null) &&
    JSON.stringify(prev.cells) === JSON.stringify(entries)
  ) {
    return prev;
  }
  const idx = {
    version: meta.version,
    updated: new Date().toISOString(),
    core_px: meta.core_px,
    ...(meta.extra || {}),
    cells: entries,
  };
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(idxPath, JSON.stringify(idx, null, 1) + "\n");
  return idx;
}

export async function main() {
  const MODE = (process.env.MODE || "upscale-z9").trim();
  if (!VALID_MODES.has(MODE)) throw new Error(`Unsupported MODE '${MODE}' (expected ${[...VALID_MODES].join(", ")})`);

  const AREA = (process.env.AREA || "populated").trim();
  const BLOCKS_INPUT = (process.env.BLOCKS || "").split(/[\s,]+/).filter(Boolean);
  const RESUME_JOBS = (process.env.RESUME_JOBS || "").split(/[\s,]+/).filter(Boolean);
  const MAX_BLOCKS = Math.min(200, Math.max(1, Math.floor(Number(process.env.MAX_BLOCKS ?? 50))));
  const MAX_USD = Math.min(35, Math.max(0.1, Number(process.env.MAX_USD ?? 20)));
  const CHUNK_MAX_REQUESTS = Math.min(250, Math.max(1, Math.floor(Number(process.env.CHUNK_MAX_REQUESTS ?? 40))));
  const REBUILD = process.env.REBUILD === "1";
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
  const T = path.join(TILES_DIR, "tiles");
  const MOCK = process.env.PIPELINE_MOCK === "1";
  const RUN_ID = process.env.GITHUB_RUN_ID ? `batch-${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}` : `batch-local-${Date.now()}`;
  const RUN_URL = process.env.GITHUB_RUN_ID
    ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}` : null;

  const cellsDef = loadCells();
  const order = buildOrder(cellsDef);
  let fgSet = null;
  if (MODE === "fg" && !BLOCKS_INPUT.length) {
    fgSet = new Set(JSON.parse(fs.readFileSync(path.join(here, "fg-blocks.json"), "utf8")).blocks);
  }
  let candidates = buildMacroBlockList(cellsDef, AREA, BLOCKS_INPUT);
  if (fgSet) candidates = candidates.filter((b) => fgSet.has(b.id));
  const candidateById = new Map(candidates.map((b) => [b.id, b]));

  const maskSecretLocal = (s) => {
    const k = process.env.GEMINI_API_KEY || "";
    return k ? String(s).split(k).join("***") : String(s);
  };
  const log = (...a) => console.log(maskSecretLocal(a.join(" ")));

  const targetDirForMode = {
    "upscale-z9": "stitched-2k",
    aux: "aux",
    night: "night",
    fg: "fg",
  }[MODE];

  const existingFgIdx = (() => {
    try { return JSON.parse(fs.readFileSync(path.join(T, "fg", "index.json"), "utf8")); } catch { return {}; }
  })();
  const fgDoneBlocks = new Set(Array.isArray(existingFgIdx?.blocks) ? existingFgIdx.blocks : []);
  const fgProcessedCells = new Set(Array.isArray(existingFgIdx?.processed_cells) ? existingFgIdx.processed_cells : []);

  const hasStitchedBase = (blk) =>
    blk.cells.filter((c) => !SEA_IDS.has(c.id)).every((c) => fs.existsSync(path.join(T, "stitched", c.area, `${c.id}.webp`)));
  const blockDone = (blk) => {
    const modelCells = blk.cells.filter((c) => !SEA_IDS.has(c.id));
    if (MODE === "fg") {
      return fgDoneBlocks.has(blk.id) || blk.cells.every((c) => fgProcessedCells.has(c.id));
    }
    return modelCells.every((c) => fs.existsSync(path.join(T, targetDirForMode, c.area, `${c.id}.webp`)));
  };

  const resForMode = MODE === "upscale-z9" ? "4K" : "2K";
  let selected = [];
  if (RESUME_JOBS.length) {
    log(`NB3 Batch [${MODE}] area=${AREA}: resuming ${RESUME_JOBS.length} completed job(s): ${RESUME_JOBS.join(", ")}`);
    if (PLAN) return;
  } else {
    const eligible = candidates.filter((b) => hasStitchedBase(b) && (REBUILD || !blockDone(b)));
    const reqsPerBlock = MODE === "aux" ? 2 : 1;
    const estPerBlockUsd = estimateGeminiUsd(null, { resolution: resForMode, batch: true }) * reqsPerBlock;
    const usdCapBlocks = Math.floor(MAX_USD / Math.max(1e-6, estPerBlockUsd));
    selected = eligible.slice(0, Math.min(MAX_BLOCKS, usdCapBlocks));
    const estTotalUsd = +(selected.length * estPerBlockUsd).toFixed(2);

    log(`NB3 Batch [${MODE}] area=${AREA}: ${selected.length} queued of ${eligible.length} eligible (${candidates.length} total blocks), ` +
      `est ~$${estTotalUsd.toFixed(2)} (cap $${MAX_USD.toFixed(2)}, chunk <= ${CHUNK_MAX_REQUESTS} reqs), Google $0`);
    if (PLAN) return;
    if (!selected.length) {
      log("Nothing to do: no eligible blocks with canonical stitched cores.");
      return;
    }
  }

  let renderer = null;
  let geminiBase = process.env.GEMINI_BASE_URL;
  let apiKey = process.env.GEMINI_API_KEY;
  if (MOCK) {
    const { startRenderer } = await import("./mock.mjs");
    renderer = await startRenderer({ requestCap: 0 });
    geminiBase = renderer.geminiBase;
    apiKey = "mock-gemini-key";
  } else if (!apiKey) {
    throw new Error("GEMINI_API_KEY is required");
  }

  try {
    const mosaics = new Map();
    const pendingAux = new Map();
    const touchedBlocks = new Set();
    let writtenCells = 0;
    let streamedSucceeded = 0;
    let streamedFailed = 0;
    let streamedCostUsd = 0;

    const extractImg = (respObj) => {
      const parts = respObj?.candidates?.[0]?.content?.parts || [];
      const p = parts.find((x) => x.inlineData || x.inline_data);
      const inline = p?.inlineData || p?.inline_data;
      return inline?.data ? Buffer.from(inline.data, "base64") : null;
    };

    const handleRow = async (row, meta = {}) => {
      if (meta.ok) streamedSucceeded++;
      else if (row) streamedFailed++;
      if (Number.isFinite(meta.costUsd)) streamedCostUsd += meta.costUsd;

      const imgBuf = extractImg(row?.response);
      if (!imgBuf) return;

      if (MODE === "upscale-z9") {
        const blk = candidateById.get(row.key);
        if (!blk) {
          log(`warning: ignoring upscale-z9 result for out-of-scope block '${row.key}'`);
          return;
        }
        const slices = await sliceQuadRaw(imgBuf, CELL_PX * 2, 3);
        const slots = blk.slots.filter(({ cell }) => cell && blk.writeIds.has(cell.id));
        await Promise.all(slots.map(async ({ slot, cell }) => {
          const outPath = path.join(T, "stitched-2k", cell.area, `${cell.id}.webp`);
          fs.mkdirSync(path.dirname(outPath), { recursive: true });
          await sharp(slices[slot], { raw: { width: CELL_PX * 2, height: CELL_PX * 2, channels: 3 } })
            .webp({ quality: 92 })
            .toFile(outPath);
          writtenCells++;
        }));
        touchedBlocks.add(blk.id);
      } else if (MODE === "aux") {
        const m = /^(.+)::(norm|seg)$/.exec(String(row.key || ""));
        if (!m) return;
        const [, blkId, kind] = m;
        const blk = candidateById.get(blkId);
        if (!blk) {
          log(`warning: ignoring aux result for out-of-scope block '${blkId}'`);
          return;
        }
        const pair = pendingAux.get(blkId) || {};
        pair[kind] = imgBuf;
        if (!pair.norm || !pair.seg) {
          pendingAux.set(blkId, pair);
          return;
        }
        pendingAux.delete(blkId);
        const [normSlices, segSlices] = await Promise.all([
          sliceQuadRaw(pair.norm, CELL_PX, 3),
          sliceQuadRaw(pair.seg, CELL_PX, 3),
        ]);
        const slots = blk.slots.filter(({ cell }) => cell && blk.writeIds.has(cell.id));
        await Promise.all(slots.map(async ({ slot, cell }) => {
          const packed = await packAuxCellVp8l(normSlices[slot], segSlices[slot], { size: AUX_SIZE });
          const outPath = path.join(T, "aux", cell.area, `${cell.id}.webp`);
          fs.mkdirSync(path.dirname(outPath), { recursive: true });
          fs.writeFileSync(outPath, packed.webp);
          writtenCells++;
        }));
        touchedBlocks.add(blk.id);
      } else if (MODE === "night") {
        const blk = candidateById.get(row.key);
        if (!blk) {
          log(`warning: ignoring night result for out-of-scope block '${row.key}'`);
          return;
        }
        let daySlices = mosaics.get(blk.id);
        mosaics.delete(blk.id);
        const nightPromise = sliceQuadRaw(imgBuf, CELL_PX, 3);
        if (!daySlices) {
          daySlices = (await composeStitched2x2(T, blk, { sizePerCell: CELL_PX, encodePng: false })).slices;
        }
        const nightSlices = await nightPromise;
        const slots = blk.slots.filter(({ cell }) => cell && blk.writeIds.has(cell.id));
        await Promise.all(slots.map(async ({ slot, cell }) => {
          const auxPath = path.join(T, "aux", cell.area, `${cell.id}.webp`);
          let auxRgba = null;
          if (fs.existsSync(auxPath)) {
            auxRgba = await sharp(fs.readFileSync(auxPath)).ensureAlpha().resize(NIGHT_SIZE, NIGHT_SIZE, { fit: "fill", kernel: sharp.kernel.nearest }).raw().toBuffer();
          }
          const lm = await extractNightLightmap(daySlices[slot], nightSlices[slot], { auxRgba256: auxRgba, size: NIGHT_SIZE });
          const outPath = path.join(T, "night", cell.area, `${cell.id}.webp`);
          fs.mkdirSync(path.dirname(outPath), { recursive: true });
          fs.writeFileSync(outPath, lm.webp);
          writtenCells++;
        }));
        touchedBlocks.add(blk.id);
      } else if (MODE === "fg") {
        const blk = candidateById.get(row.key);
        if (!blk) {
          log(`warning: ignoring fg result for out-of-scope block '${row.key}'`);
          return;
        }
        let daySlices = mosaics.get(blk.id);
        mosaics.delete(blk.id);
        const fgPromise = sliceQuadRaw(imgBuf, CELL_PX, 4);
        if (!daySlices) {
          daySlices = (await composeStitched2x2(T, blk, { sizePerCell: CELL_PX, encodePng: false })).slices;
        }
        const slices = await fgPromise;
        const slots = blk.slots.filter(({ cell }) => cell && blk.writeIds.has(cell.id));
        await Promise.all(slots.map(async ({ slot, cell }) => {
          const raw = slices[slot];
          const auxPath = path.join(T, "aux", cell.area, `${cell.id}.webp`);
          let auxRgba = null;
          if (fs.existsSync(auxPath)) {
            auxRgba = await sharp(fs.readFileSync(auxPath))
              .ensureAlpha()
              .resize(AUX_SIZE, AUX_SIZE, { fit: "fill", kernel: sharp.kernel.nearest })
              .raw()
              .toBuffer();
          }
          const san = sanitizeFgCell(raw, daySlices[slot], { size: CELL_PX, auxRgba, auxSize: AUX_SIZE });
          if (san.rejectedCell || san.wipedBlocks > 0) {
            log(`fg sanitize ${cell.id}: rejected=${san.rejectedCell} wipedBlocks=${san.wipedBlocks} opaque=${san.opaque}`);
          }
          if (san.opaque < CELL_PX * CELL_PX * 0.005) {
            fs.rmSync(path.join(T, "fg", cell.area, `${cell.id}.webp`), { force: true });
            return;
          }
          const outPath = path.join(T, "fg", cell.area, `${cell.id}.webp`);
          fs.mkdirSync(path.dirname(outPath), { recursive: true });
          await sharp(san.rgba, { raw: { width: CELL_PX, height: CELL_PX, channels: 4 } })
            .webp({ quality: 90, alphaQuality: 100 })
            .toFile(outPath);
          writtenCells++;
        }));
        for (const c of blk.cells) fgProcessedCells.add(c.id);
        const allNonSeaInScope = blk.slots.every(({ cell }) => !cell || SEA_IDS.has(cell.id) || blk.writeIds.has(cell.id));
        if (allNonSeaInScope) fgDoneBlocks.add(blk.id);
        touchedBlocks.add(blk.id);
      }
    };

    const syncLayerIndex = async () => {
      if (MODE === "upscale-z9") {
        await stitchHires(T, order, log);
        return;
      }
      const entries = {};
      for (const c of order) {
        const rel = `${c.area}/${c.id}.webp`;
        const p = path.join(T, targetDirForMode, rel);
        if (!fs.existsSync(p)) continue;
        entries[c.id] = { i: c.i, j: c.j, area: c.area, file: rel, sha256: sha256(fs.readFileSync(p)) };
      }
      if (MODE === "aux") {
        writeLayerIndexIdempotent(T, "aux", { version: "aux-v1", core_px: AUX_SIZE }, entries);
      } else if (MODE === "night") {
        writeLayerIndexIdempotent(T, "night", { version: "night-v1", core_px: NIGHT_SIZE }, entries);
      } else if (MODE === "fg") {
        writeLayerIndexIdempotent(
          T,
          "fg",
          {
            version: "fg-v1",
            core_px: CELL_PX,
            extra: { blocks: [...fgDoneBlocks].sort(), processed_cells: [...fgProcessedCells].sort() },
          },
          entries,
        );
      }
    };

    let batchOut = null;
    let batchErr = null;
    try {
      if (RESUME_JOBS.length) {
        batchOut = await resumeBatchJobs({
          jobNames: RESUME_JOBS,
          baseUrl: geminiBase,
          apiKey,
          intervalMs: MOCK ? 10 : 15_000,
          resolution: resForMode,
          onRow: handleRow,
          storeResponses: false,
          log,
        });
      } else {
        const perBlockItems = new Array(selected.length);
        let selIdx = 0;
        await Promise.all(Array.from({ length: Math.min(4, selected.length) }, async () => {
          while (selIdx < selected.length) {
            const k = selIdx++;
            const blk = selected[k];
            const { png, slices } = await composeStitched2x2(T, blk, { sizePerCell: CELL_PX });
            if (MODE === "night" || MODE === "fg") mosaics.set(blk.id, slices);
            if (MODE === "upscale-z9") {
              perBlockItems[k] = [{
                key: blk.id,
                request: buildGeminiRequest({
                  inputs: [{ mimeType: "image/png", buf: png }],
                  task: "UPSCALE",
                  resolution: "4K",
                }),
              }];
            } else if (MODE === "aux") {
              const level = blk.high ? "HIGH" : "MEDIUM";
              perBlockItems[k] = [
                {
                  key: `${blk.id}::norm`,
                  request: buildGeminiRequest({
                    text: AUX_NORMAL_PROMPT,
                    inputs: [{ mimeType: "image/png", buf: png }],
                    resolution: "2K",
                    thinkingLevel: level,
                  }),
                },
                {
                  key: `${blk.id}::seg`,
                  request: buildGeminiRequest({
                    text: AUX_SEG_PROMPT,
                    inputs: [{ mimeType: "image/png", buf: png }],
                    resolution: "2K",
                    thinkingLevel: level,
                  }),
                },
              ];
            } else if (MODE === "night") {
              perBlockItems[k] = [{
                key: blk.id,
                request: buildGeminiRequest({
                  text: NIGHT_PROMPT,
                  inputs: [{ mimeType: "image/png", buf: png }],
                  resolution: "2K",
                  thinkingLevel: "MEDIUM",
                }),
              }];
            } else if (MODE === "fg") {
              perBlockItems[k] = [{
                key: blk.id,
                request: buildGeminiRequest({
                  text: FG_PROMPT,
                  inputs: [{ mimeType: "image/png", buf: png }],
                  resolution: "2K",
                  background: "TRANSPARENT",
                  thinkingLevel: "MEDIUM",
                }),
              }];
            }
          }
        }));
        const items = perBlockItems.flat();

        batchOut = await runBatchChunked({
          items,
          model: NB3_MODEL,
          baseUrl: geminiBase,
          apiKey,
          displayName: `${RUN_ID}-${MODE}`,
          maxRequests: CHUNK_MAX_REQUESTS,
          intervalMs: MOCK ? 10 : 15_000,
          resolution: resForMode,
          onRow: handleRow,
          storeResponses: false,
          log,
        });
      }
    } catch (e) {
      batchErr = e;
    }

    if (pendingAux.size > 0) {
      log(`warning: ${pendingAux.size} aux block(s) incomplete (missing norm or seg pair): ${[...pendingAux.keys()].slice(0, 10).join(", ")}`);
    }

    const hasWrittenOutputs = writtenCells > 0 || touchedBlocks.size > 0;
    if (hasWrittenOutputs) {
      await syncLayerIndex();
      const runsDir = path.join(T, "runs");
      fs.mkdirSync(runsDir, { recursive: true });
      fs.writeFileSync(path.join(runsDir, `${RUN_ID}.json`), JSON.stringify({
        run_id: RUN_ID,
        kind: `batch-${MODE}`,
        url: RUN_URL,
        ts: new Date().toISOString(),
        area: AREA,
        mode: MODE,
        ...(RESUME_JOBS.length ? { resumed_jobs: RESUME_JOBS } : {}),
        ...(batchErr ? { partial: true, error: maskSecretLocal(batchErr?.message || String(batchErr)).slice(0, 300) } : {}),
        blocks: touchedBlocks.size ? [...touchedBlocks] : selected.map((b) => b.id),
        written_cells: writtenCells,
        gemini: {
          calls: batchOut?.totals?.succeeded ?? streamedSucceeded,
          failed: batchOut?.totals?.failed ?? streamedFailed,
          cost_usd: batchOut?.totals?.cost_usd ?? +streamedCostUsd.toFixed(6),
          batch: true,
        },
        google: { requests: 0, root_requests: 0, est_usd: 0 },
      }, null, 1) + "\n");
    }

    if (batchErr) throw batchErr;

    if (batchOut.totals.succeeded === 0 || (MODE !== "fg" && writtenCells === 0)) {
      throw new Error(
        `NB3 Batch [${MODE}] produced no usable outputs (${batchOut.totals.succeeded} succeeded, ${batchOut.totals.failed} failed, ${writtenCells} cell outputs written)`,
      );
    }

    const processedBlocks = touchedBlocks.size || selected.length;
    log(`NB3 Batch [${MODE}] complete: ${processedBlocks} blocks, ${writtenCells} cell outputs written, ` +
      `${batchOut.totals.succeeded} succeeded, ${batchOut.totals.failed} failed, $${batchOut.totals.cost_usd.toFixed(4)} batch USD`);
  } finally {
    if (renderer) await renderer.close();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
