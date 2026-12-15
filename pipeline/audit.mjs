// Land/water audit of every stitched core against OpenStreetMap (#138). Free: stitched
// (stylized) cores and OSM only; no raw renders, no paid calls.
//
// For each core, pixels are classified by colour (water, surf, sand, dark) and compared
// with the OSM water of the same cell in the grid projection (osmwater.mjs: sea seaward
// of the coastline, river and estuary polygons, river and stream centrelines). A band
// around every OSM shoreline is ignored, because the model's waterline legitimately sits
// up to about 40 m from OSM's line. Per cell, as a share of the core:
//   land_offshore  not water or surf, more than 50 m (sea) / 11 m (river) into OSM water;
//                  grey or white structures in a river (bridges, boats) do not count, nor
//                  anything on an OSM bridge deck (bridges.json; the composite keeps it, #165)
//   water_on_land  solid water (not pools: 25 px blobs) more than 40 m / 18 m into OSM land
//   dark           solid dark or black blotches (not line work)
//   rock           rock, cliff or other non-sand ground on the sandy shore (OSM land
//                  within 30 m of the coastline, and OSM sea within 32 m of it)
// score = land_offshore + water_on_land + 3 dark + 2 rock; a cell is suspect when any
// metric passes its threshold (THRESHOLDS).
//
//   node audit.mjs      reads TILES_DIR/tiles/stitched, writes tiles/qa/audit.md,
//                       tiles/qa/audit.json and crops in tiles/qa/audit/<cell>.jpg
// Map data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX } from "./grid.mjs";
import { seaBinary, riverBinary, chamfer, boxBlur, OSM_ATTRIBUTION } from "./osmwater.mjs";
import { isWater, isSurf, isSand, isDark, isBlack, isStructure, bridgeMask } from "./water.mjs";
import { createWorkerPool, defaultThreads } from "./seapool.mjs";
import { codeHash } from "./stitchcache.mjs";

/** Everything a cell's audit row depends on besides its core (#125: unchanged rows are reused). */
export const auditCodeHash = () => codeHash(["audit.mjs", "osmwater.mjs", "water.mjs", "river.mjs", "grid.mjs", "river.json", "bridges.json", "../tools/grid/params.json", "../tools/grid/cache/overpass1.json"]);

export const AUDIT_VERSION = "audit-v1";
const C = CELL_PX, H = C / 2, PAD = 256; // > every band, so capped distances never hide a pixel
export const BANDS = { sea_water: 200, river_water: 44, sea_land: 160, river_land: 72, shore_land: 120, shore_sea: 128 };
export const THRESHOLDS = { land_offshore: 0.01, water_on_land: 0.01, dark: 0.003, rock: 0.015 };
export const WEIGHTS = { land_offshore: 1, water_on_land: 1, dark: 3, rock: 2 };
const isVeg = (r, g, b) => g > r + 6 && g > b + 6;
/** Sand including wet and shaded sand: warm (red well above blue) and not dark. Rock is greyer or darker. */
const isSandy = (r, g, b) => isSand(r, g, b) || (r >= g && g >= b - 4 && r > 0 && (r - b) / r > 0.35 && 0.299 * r + 0.587 * g + 0.114 * b > 105);

/** OSM masks around the core of (i, j): sea, any water (incl. streams), distances both ways. */
export function osmCell(i, j) {
  const S = C + 2 * PAD, X0 = i * C - H - PAD, Y0 = j * C - H - PAD;
  const sea = seaBinary(X0, Y0, S, S), riv = riverBinary(X0, Y0, S, { lines: true });
  const water = new Uint8Array(S * S), land = new Uint8Array(S * S), notSea = new Uint8Array(S * S);
  let any = false, anySea = false, allSea = true, allWater = true;
  for (let q = 0; q < S * S; q++) {
    const s = sea[q], w = s | riv[q];
    water[q] = w; land[q] = 1 - w; notSea[q] = 1 - s;
    if (w) any = true; else allWater = false;
    if (s) anySea = true; else allSea = false;
  }
  if (!any) return { S, sea, water, none: true };
  const bridge = bridgeMask(X0, Y0, S);
  const dWater = allWater ? new Float32Array(S * S).fill(PAD) : chamfer(water, S, S, PAD);
  const dLand = allWater ? new Float32Array(S * S) : chamfer(land, S, S, PAD);
  const dSea = !anySea ? new Float32Array(S * S).fill(PAD) : allSea ? new Float32Array(S * S) : chamfer(notSea, S, S, PAD);
  // dWater: into the water from land; dLand: into land from any water; dSea: from the sea
  return { S, sea, water, bridge, dWater, dLand, dSea, none: false };
}

/**
 * Audit one core: `rgb` raw 896 x 896 x 3. Returns { metrics, score, suspect, reasons,
 * masks } where masks (Uint8, one per core pixel) marks: 1 land offshore, 2 water on
 * land, 4 dark blotch, 8 rock on the shore, 16 OSM water (for the crop).
 */
export function auditCore(i, j, rgb, osm = osmCell(i, j)) {
  const N = C * C, { S } = osm;
  const waterF = osm.none ? null : new Float32Array(N);
  const darkF = new Float32Array(N);
  let anyWaterF = false, anyDarkF = false;
  for (let p = 0; p < N; p++) {
    const p3 = p * 3, r = rgb[p3], g = rgb[p3 + 1], b = rgb[p3 + 2];
    if (waterF && isWater(r, g, b) && !isDark(r, g, b)) { waterF[p] = 1; anyWaterF = true; }
    if (isBlack(r, g, b)) { darkF[p] = 1; anyDarkF = true; }
  }
  const waterSolid = waterF && anyWaterF ? boxBlur(waterF, C, C, 12) : null;
  const darkSolid = anyDarkF ? boxBlur(darkF, C, C, 8) : null;
  const mask = new Uint8Array(N);
  const n = { land_offshore: 0, water_on_land: 0, dark: 0, rock: 0 };
  for (let y = 0; y < C; y++) {
    const qBase = (y + PAD) * S + PAD, pBase = y * C;
    for (let x = 0; x < C; x++) {
      const p = pBase + x, q = qBase + x, p3 = p * 3;
      const r = rgb[p3], g = rgb[p3 + 1], b = rgb[p3 + 2];
      if (darkSolid && darkSolid[p] > 0.6) { mask[p] |= 4; n.dark++; }
      if (osm.none) continue;
      const seaPx = osm.sea[q];
      if (osm.water[q]) {
        mask[p] |= 16;
        const band = seaPx ? BANDS.sea_water : BANDS.river_water;
        if (osm.dWater[q] > band && !(isWater(r, g, b) || isSurf(r, g, b)) && !isDark(r, g, b) && (seaPx || !isStructure(r, g, b)) && !(osm.bridge && osm.bridge[q] > 0.5)) { mask[p] |= 1; n.land_offshore++; }
        if (seaPx && osm.dWater[q] <= BANDS.shore_sea && !(isWater(r, g, b) || isSurf(r, g, b) || isSandy(r, g, b) || isVeg(r, g, b))) { mask[p] |= 8; n.rock++; }
      } else {
        // land: the sea band applies when OSM sea lies within it
        const band = osm.dSea[q] <= BANDS.sea_land ? BANDS.sea_land : BANDS.river_land;
        if (waterSolid && osm.dLand[q] > band && waterSolid[p] > 0.85) { mask[p] |= 2; n.water_on_land++; }
        if (osm.dSea[q] <= BANDS.shore_land && !(isWater(r, g, b) || isSurf(r, g, b) || isSandy(r, g, b) || isVeg(r, g, b))) { mask[p] |= 8; n.rock++; }
      }
    }
  }
  const metrics = Object.fromEntries(Object.entries(n).map(([k, v]) => [k, +(v / N).toFixed(4)]));
  const score = +Object.entries(WEIGHTS).reduce((s, [k, w]) => s + w * metrics[k], 0).toFixed(4);
  const reasons = Object.keys(THRESHOLDS).filter((k) => metrics[k] > THRESHOLDS[k]);
  let osmShare = 0;
  if (!osm.none) for (let y = 0; y < C; y += 4) for (let x = 0; x < C; x += 4) osmShare += osm.water[(y + PAD) * S + x + PAD];
  return { metrics, score, suspect: reasons.length > 0, reasons, osm_water_share: +((osmShare * 16) / N).toFixed(3), mask };
}
/** Crop: stylized core | the same with OSM water outlined and the audit marks. */
export async function auditCrop(rgb, res, size = 448) {
  const N = C * C, o = Buffer.from(rgb);
  const col = { 1: [255, 0, 200], 2: [255, 230, 0], 4: [255, 40, 40], 8: [255, 140, 0] };
  for (let p = 0; p < N; p++) {
    const m = res.mask[p];
    for (const k of [4, 1, 2, 8]) if (m & k) { for (let c = 0; c < 3; c++) o[p * 3 + c] = Math.round(o[p * 3 + c] * 0.45 + col[k][c] * 0.55); break; }
    // OSM water edge in cyan
    const x = p % C, y = (p / C) | 0;
    if (x > 0 && y > 0 && ((m & 16) !== (res.mask[p - 1] & 16) || (m & 16) !== (res.mask[p - C] & 16))) { o[p * 3] = 0; o[p * 3 + 1] = 229; o[p * 3 + 2] = 255; }
  }
  const [a, b] = await Promise.all([
    sharp(rgb, { raw: { width: C, height: C, channels: 3 } }).resize(size, size).raw().toBuffer(),
    sharp(o, { raw: { width: C, height: C, channels: 3 } }).resize(size, size).raw().toBuffer(),
  ]);
  const wOut = 2 * size + 6, combined = Buffer.alloc(wOut * size * 3, 255);
  const s3 = size * 3, w3 = wOut * 3, rOff = (size + 6) * 3;
  for (let y = 0; y < size; y++) {
    a.copy(combined, y * w3, y * s3, (y + 1) * s3);
    b.copy(combined, y * w3 + rOff, y * s3, (y + 1) * s3);
  }
  return sharp(combined, { raw: { width: wOut, height: size, channels: 3 } }).jpeg({ quality: 80 });
}

// ---------------- CLI ----------------
async function main() {
  const here = path.dirname(fileURLToPath(import.meta.url));
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(here, "..", "tiles-out"));
  const T = path.join(TILES_DIR, "tiles");
  const index = JSON.parse(fs.readFileSync(path.join(T, "stitched", "index.json"), "utf8"));
  const cov = fs.existsSync(path.join(T, "coverage.json")) ? JSON.parse(fs.readFileSync(path.join(T, "coverage.json"), "utf8")) : { cells: {} };
  const QA = path.join(T, "qa"), CROPS = path.join(QA, "audit");
  fs.mkdirSync(CROPS, { recursive: true });
  const CROP_TOP = Number(process.env.AUDIT_CROPS || 40);
  const rows = [], t0 = Date.now();
  const ids = Object.keys(index.cells);
  // incremental (#125): a cell whose core (raw-pixel hash in index.json) and audit code are
  // unchanged keeps its scores, and its crop when it has one; FULL_STITCH=1 rescores all
  const code = auditCodeHash();
  let prev = null;
  try { prev = JSON.parse(fs.readFileSync(path.join(QA, "audit.json"), "utf8")); } catch { /* first audit */ }
  const full = ["1", "true"].includes(String(process.env.FULL_STITCH || "").toLowerCase());
  const reusable = !full && prev?.code === code ? prev.cells : {};
  const load = async (e) => sharp(path.join(T, "stitched", e.file)).removeAlpha().raw().toBuffer();
  const todo = [];
  const reusedById = new Map();
  for (const id of ids) {
    const e = index.cells[id];
    const old = e.core_raw_sha256 && reusable[id]?.core_raw_sha256 === e.core_raw_sha256 ? reusable[id] : null;
    if (old) reusedById.set(id, { osm_water_share: old.osm_water_share, metrics: old.metrics, score: old.score, suspect: old.suspect, reasons: old.reasons });
    else todo.push({ id, e, file: path.join(T, "stitched", e.file) });
  }
  const scoredById = new Map();
  let pool = null;
  const threads = defaultThreads();
  try {
    if (todo.length >= 2 && threads > 1) {
      pool = createWorkerPool(threads);
      for (let off = 0; off < todo.length; off += 32) {
        const part = todo.slice(off, off + 32);
        const resList = await pool.map(part, (t) => ({ kind: "audit", payload: { i: t.e.i, j: t.e.j, file: t.file } }));
        part.forEach((t, k) => scoredById.set(t.id, resList[k]));
        const done = Math.min(ids.length, reusedById.size + off + part.length);
        if (done >= 100 && Math.floor((done - part.length) / 100) < Math.floor(done / 100)) {
          console.log(`audit: ${Math.floor(done / 100) * 100}/${ids.length} (${((Date.now() - t0) / 1000).toFixed(0)} s)`);
        }
      }
    } else {
      for (const t of todo) {
        const raw = await load(t.e);
        const r = auditCore(t.e.i, t.e.j, raw);
        scoredById.set(t.id, { osm_water_share: r.osm_water_share, metrics: r.metrics, score: r.score, suspect: r.suspect, reasons: r.reasons });
      }
    }
    const scored = todo.length;
    for (const id of ids) {
      const e = index.cells[id];
      const s = cov.cells[id] || {};
      const old = reusedById.get(id);
      const res = old || scoredById.get(id);
      rows.push({ id, i: e.i, j: e.j, area: e.area, status: s.status ?? e.status, review: s.review?.mark ?? null, prompt_version: e.prompt_version,
        procedural_sea: !!e.procedural_sea, osm_water_composite: !!e.osm_water, osm_water_share: res.osm_water_share, metrics: res.metrics, score: res.score, suspect: res.suspect, reasons: res.reasons,
        core_raw_sha256: e.core_raw_sha256 ?? null, reused: !!old });
    }
    rows.sort((a, b) => b.score - a.score || a.id.localeCompare(b.id));
    // crops: the CROP_TOP worst plus every suspect or flagged cell up to 120
    const cropIds = new Set(rows.slice(0, CROP_TOP).map((r) => r.id));
    for (const r of rows) if ((r.suspect || r.status === "flagged") && cropIds.size < 120) cropIds.add(r.id);
    const cropJobs = [];
    for (const r of rows) {
      const f = path.join(CROPS, `${r.id}.jpg`);
      if (cropIds.has(r.id) && !(r.reused && fs.existsSync(f))) {
        cropJobs.push({ r, file: path.join(T, "stitched", index.cells[r.id].file), outFile: f });
      }
      delete r.reused;
    }
    const crops = cropJobs.length;
    if (cropJobs.length >= 2 && threads > 1) {
      pool ??= createWorkerPool(threads);
      await pool.map(cropJobs, (j) => ({ kind: "auditCrop", payload: { i: j.r.i, j: j.r.j, file: j.file, outFile: j.outFile, size: 448 } }));
    } else {
      for (const j of cropJobs) {
        const raw = await sharp(j.file).removeAlpha().raw().toBuffer();
        const res = auditCore(j.r.i, j.r.j, raw);
        await (await auditCrop(raw, res)).toFile(j.outFile);
      }
    }
    // crops of cells no longer in the list go
    for (const f of fs.readdirSync(CROPS)) if (f.endsWith(".jpg") && !cropIds.has(f.slice(0, -4))) fs.rmSync(path.join(CROPS, f));
    const suspect = rows.filter((r) => r.suspect);
    const out = { version: AUDIT_VERSION, code, updated: new Date().toISOString(), stitch_version: index.version, osm_water: index.osm_water ?? null,
      bands_px: BANDS, thresholds: THRESHOLDS, weights: WEIGHTS, attribution: `Water mask: ${OSM_ATTRIBUTION}`,
      totals: { cells: rows.length, suspect: suspect.length, by_reason: Object.fromEntries(Object.keys(THRESHOLDS).map((k) => [k, rows.filter((r) => r.reasons.includes(k)).length])) },
      cells: Object.fromEntries(rows.map((r) => [r.id, r])) };
    fs.writeFileSync(path.join(QA, "audit.json"), JSON.stringify(out, null, 1) + "\n");
    const pct = (v) => `${(100 * v).toFixed(1)} %`;
    const md = ["# Land/water audit against OpenStreetMap (#138)", "",
      `Updated ${out.updated}. Stitcher ${index.version}${index.osm_water ? `, water from OSM (${index.osm_water})` : ""}. Stylized cores and OpenStreetMap only; raw renders are never shown.`, "",
      `**${rows.length} cells scored, ${suspect.length} suspect** (${Object.entries(out.totals.by_reason).map(([k, v]) => `${k.replace(/_/g, " ")} ${v}`).join(", ")}).`, "",
      "How it works: each core's pixels are classified by colour and compared with the OSM water of the same cell in the grid projection (sea seaward of the coastline, river and estuary polygons, river and stream lines). A band along every OSM shoreline is ignored (40 to 50 m at sea, 11 to 18 m on rivers; OSM's stream and canal lines carry no width, so canals drawn wider than about 36 m still show up). Metrics are shares of the core:",
      "- **land offshore**: not water or surf, more than 50 m into OSM sea (11 m into a river; bridges and boats, grey or white, do not count);",
      "- **water on land**: solid water (blobs, not pools) more than 40 m into OSM land (18 m from a river);",
      "- **dark**: solid dark or black blotches;",
      "- **rock**: rock, cliff or other non-sand ground on the sandy shore (within about 30 m of the coastline).",
      `Score = ${Object.entries(WEIGHTS).map(([k, w]) => `${w === 1 ? "" : `${w} `}${k.replace(/_/g, " ")}`).join(" + ")}. Suspect when any metric passes ${Object.entries(THRESHOLDS).map(([k, v]) => `${k.replace(/_/g, " ")} ${pct(v)}`).join(", ")}.`, "",
      "Crops: left the stitched cell, right the same with the OSM shoreline (cyan) and the marks: magenta land offshore, yellow water on land, red dark blotch, orange rock on the shore.", "",
      "## Ranked (suspect and worst cells)", "",
      "| # | Cell | Area | Score | Land offshore | Water on land | Dark | Rock | Reasons | Status | Prompt | Crop |", "|---|---|---|---|---|---|---|---|---|---|---|---|"];
    rows.forEach((r, k) => {
      if (!cropIds.has(r.id)) return;
      md.push(`| ${k + 1} | ${r.id} | ${r.area} | ${r.score.toFixed(3)} | ${pct(r.metrics.land_offshore)} | ${pct(r.metrics.water_on_land)} | ${pct(r.metrics.dark)} | ${pct(r.metrics.rock)} | ${r.reasons.join(", ") || "-"} | ${r.status ?? "-"}${r.review ? ` (${r.review}ed)` : ""} | ${r.procedural_sea ? "procedural sea" : r.prompt_version ?? "-"} | [crop](audit/${r.id}.jpg) |`);
    });
    md.push("", "## Crops", "");
    for (const r of rows) if (cropIds.has(r.id) && r.suspect) md.push(`### ${r.id} (${r.reasons.join(", ")})`, "", `![${r.id}](audit/${r.id}.jpg)`, "");
    md.push("## Every cell", "", "| Cell | Score | Land offshore | Water on land | Dark | Rock | OSM water |", "|---|---|---|---|---|---|---|");
    for (const r of [...rows].sort((a, b) => a.id.localeCompare(b.id, "en", { numeric: true }))) md.push(`| ${r.id} | ${r.score.toFixed(3)} | ${pct(r.metrics.land_offshore)} | ${pct(r.metrics.water_on_land)} | ${pct(r.metrics.dark)} | ${pct(r.metrics.rock)} | ${pct(r.osm_water_share)} |`);
    md.push("", `Attribution: 3D base data: Google. Image models: xAI Grok Imagine, Google Gemini. Water mask: ${OSM_ATTRIBUTION}.`, "");
    fs.writeFileSync(path.join(QA, "audit.md"), md.join("\n"));
    console.log(`audit: ${rows.length} cells (${scored} scored, ${rows.length - scored} unchanged), ${suspect.length} suspect, ${cropIds.size} crops (${crops} drawn), ${((Date.now() - t0) / 1000).toFixed(0)} s`);
  } finally {
    if (pool) await pool.close();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
