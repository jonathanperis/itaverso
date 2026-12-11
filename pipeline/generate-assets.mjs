// Nano Banana 3 illustrated asset generator (#264 sprites, #265 landmarks/cutouts/UI/og-image).
// Writes strictly to OUT_DIR ($RUNNER_TEMP/nb3-assets or .work/nb3-assets), never into TILES_DIR/tiles.
//
// Env:
//   SUITE=sprites|ui|landmarks|cutouts|all (default: sprites)
//   ITEMS=comma/space separated slug/id filter (optional)
//   MAX_CALLS=130 (clamped <= 140), MAX_USD=18.0 (clamped <= 25.0)
//   OUT_DIR=... (artifact staging root)
//   TILES_DIR=... (optional source-bucket tiles checkout with canonical stitched/ cores)
//   PIPELINE_MOCK=1 (--plan exits after cost/plan print)
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { buildOrder, loadCells } from "./order.mjs";
import {
  NB3_MODEL,
  buildGeminiRequest,
  estimateGeminiUsd,
} from "./gemini-nb3.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");
const PLAN = process.argv.includes("--plan");

const VALID_SUITES = new Set(["sprites", "ui", "landmarks", "cutouts", "all"]);
export const COST_HEADROOM = 1.4;
export const HEADING_NAMES = [
  "Up (straight UP toward top edge, 0 deg screen)",
  "Up-Right (45 deg diagonal toward top-right corner)",
  "Right (straight RIGHT toward right edge, 90 deg screen)",
  "Down-Right (135 deg diagonal toward bottom-right corner)",
  "Down (straight DOWN toward bottom edge, 180 deg screen)",
  "Down-Left (225 deg diagonal toward bottom-left corner)",
  "Left (straight LEFT toward left edge, 270 deg screen)",
  "Up-Left (315 deg diagonal toward top-left corner)",
];

const numClamp = (name, def, min, max) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < min) throw new Error(`${name} must be >= ${min}`);
  return Math.min(max, v);
};

export function ensureCompassIds(svg) {
  let out = svg;
  if (!/id=["']compass-rose["']/.test(out)) {
    out = out.replace(/<svg([^>]*)>/i, `<svg$1><g id="compass-rose">`).replace(/<\/svg>/i, `</g></svg>`);
  }
  if (!/id=["']compass-n["']/.test(out)) {
    out = out.replace(/(<text\b[^>]*>[\s\S]*?N[\s\S]*?<\/text>)/i, (m) =>
      /\bid=/.test(m) ? `<g id="compass-n">${m}</g>` : m.replace(/<text\b/i, `<text id="compass-n"`),
    );
  }
  if (!/id=["']compass-n["']/.test(out)) {
    out = out.replace(/<g id=["']compass-rose["']>/, `<g id="compass-rose"><g id="compass-n"/>`);
  }
  return out;
}

export function normalizeSvg(rawSvg, { requiredIds = [], maxBytes = 12288, label = "svg" } = {}) {
  const match = /<svg[\s\S]*<\/svg>/i.exec(String(rawSvg || ""));
  if (!match) throw new Error(`${label}: no <svg> element found in SVG_LAYERING output`);
  let svg = match[0]
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/>\s+</g, "><")
    .replace(/\s{2,}/g, " ")
    .trim();
  if (/data:image\//i.test(svg) || /<image\b/i.test(svg)) {
    throw new Error(`${label}: vector hygiene violation (contains embedded raster image)`);
  }
  for (const id of requiredIds) {
    const hasId = new RegExp(`id=["']${id}["']`).test(svg);
    if (!hasId) throw new Error(`${label}: missing required vector element id="${id}"`);
  }
  const bytes = Buffer.byteLength(svg, "utf8");
  if (bytes > maxBytes) {
    throw new Error(`${label}: vector SVG size ${bytes} B exceeds ${maxBytes} B budget`);
  }
  return { svg: svg + "\n", bytes };
}

/** Ensures transparent PNG sheets meet exact dimensions, 4-ch RGBA, and optional maxBytes palette PNG cap. */
export async function finalizeSpriteSheet(rawPngBuf, { width, height, palettePng = true, maxBytes = null } = {}) {
  const resized = await sharp(rawPngBuf)
    .ensureAlpha()
    .resize(width, height, { fit: "fill" })
    .raw()
    .toBuffer({ resolveWithObject: true });

  // Clean nearly-zero alpha fringes (< 8 -> 0) and confirm non-empty transparent alpha channel
  const px = resized.data;
  let opaqueCount = 0;
  let transparentCount = 0;
  for (let p = 0; p < width * height; p++) {
    const a = px[p * 4 + 3];
    if (a < 8) {
      px[p * 4] = 0;
      px[p * 4 + 1] = 0;
      px[p * 4 + 2] = 0;
      px[p * 4 + 3] = 0;
      transparentCount++;
    } else {
      opaqueCount++;
    }
  }
  if (transparentCount === 0 || opaqueCount === 0) {
    throw new Error(`Expected transparent alpha sheet (${width}x${height}), got opaque=${opaqueCount} transparent=${transparentCount}`);
  }

  let out = await sharp(px, { raw: { width, height, channels: 4 } })
    .png(palettePng ? { palette: true, quality: 92, effort: 4, compressionLevel: 9 } : { compressionLevel: 9 })
    .toBuffer();

  // Tighten palette colors only when an explicit byte ceiling (e.g. <= 65 KB beach sheet) was requested
  if (palettePng && maxBytes && out.length > maxBytes) {
    out = await sharp(px, { raw: { width, height, channels: 4 } })
      .png({ palette: true, colors: 128, quality: 82, dither: 0.4, compressionLevel: 9 })
      .toBuffer();
  }
  if (palettePng && maxBytes && out.length > maxBytes) {
    out = await sharp(px, { raw: { width, height, channels: 4 } })
      .png({ palette: true, colors: 64, quality: 75, dither: 0.25, effort: 10, compressionLevel: 9 })
      .toBuffer();
  }
  if (maxBytes && out.length > maxBytes) {
    throw new Error(`Sprite sheet (${width}x${height}) exceeds maxBytes budget (${out.length} > ${maxBytes})`);
  }
  return { png: out, bytes: out.length, width, height };
}

/** Derives Row-8 soft flat dark silhouette shadow row for planes.png from heading Row 2 (East) + Row 0 (North). */
export async function buildShadowRowFromHeadings(rgbaBuf, cols, totalRowsNoShadow, cellPx) {
  const fullW = cols * cellPx;
  const fullH = (totalRowsNoShadow + 1) * cellPx;
  const out = Buffer.alloc(fullW * fullH * 4);
  rgbaBuf.copy(out, 0, 0, cols * totalRowsNoShadow * cellPx * cellPx * 4);

  // Pick row 2 (East-facing silhouette) to build pure black silhouette alpha in row `totalRowsNoShadow`
  const srcRowY = Math.min(2, totalRowsNoShadow - 1) * cellPx;
  const dstRowY = totalRowsNoShadow * cellPx;
  for (let col = 0; col < cols; col++) {
    for (let y = 0; y < cellPx; y++) {
      for (let x = 0; x < cellPx; x++) {
        const s = (((srcRowY + y) * fullW) + col * cellPx + x) * 4;
        const d = (((dstRowY + y) * fullW) + col * cellPx + x) * 4;
        const a = rgbaBuf[s + 3];
        if (a > 12) {
          out[d] = 36;
          out[d + 1] = 28;
          out[d + 2] = 24;
          out[d + 3] = a;
        }
      }
    }
  }
  return out;
}

export function extractSvgFromParts(parts) {
  const list = Array.isArray(parts) ? parts : [];
  for (const p of list) {
    const inline = p?.inlineData || p?.inline_data;
    const mime = String(inline?.mimeType || inline?.mime_type || "").toLowerCase();
    if (mime.includes("svg") && inline?.data) {
      return Buffer.from(inline.data, "base64").toString("utf8");
    }
  }
  return list
    .filter((p) => typeof p?.text === "string" && p.text.length > 0)
    .map((p) => p.text)
    .join("\n");
}

async function callGeminiAsset(geminiBase, apiKey, opts) {
  const body = buildGeminiRequest(opts);
  const url = `${geminiBase.replace(/\/$/, "")}/v1beta/models/${NB3_MODEL}:generateContent`;
  const resp = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json", "x-goog-api-key": apiKey },
    body: JSON.stringify(body),
  });
  const text = await resp.text();
  if (!resp.ok) throw new Error(`Gemini HTTP ${resp.status}: ${text.slice(0, 400)}`);
  const data = JSON.parse(text);
  const parts = data?.candidates?.[0]?.content?.parts || [];
  const imgPart = parts.find((p) => {
    const inline = p?.inlineData || p?.inline_data;
    const mime = String(inline?.mimeType || inline?.mime_type || "").toLowerCase();
    return Boolean(inline?.data) && !mime.includes("svg");
  });
  const inline = imgPart?.inlineData || imgPart?.inline_data;
  const imageBuf = inline?.data ? Buffer.from(inline.data, "base64") : null;
  const est = estimateGeminiUsd(null, { resolution: opts.resolution || "2K" });
  const cost = estimateGeminiUsd(data.usageMetadata, { resolution: opts.resolution || "2K" });
  return { imageBuf, text: extractSvgFromParts(parts), usageMetadata: data.usageMetadata, costUsd: cost || est };
}

function loadCellAreaMap() {
  try {
    return new Map(buildOrder(loadCells()).map((c) => [c.id, c.area]));
  } catch {
    return new Map();
  }
}

function findStitchedCell(T, cellAreaMap, cellId) {
  if (!cellId || !fs.existsSync(T)) return null;
  const area = cellAreaMap.get(cellId);
  if (!area) return null;
  const p = path.join(T, "stitched", area, `${cellId}.webp`);
  return fs.existsSync(p) ? fs.readFileSync(p) : null;
}

export async function main() {
  const SUITE = (process.env.SUITE || "sprites").trim().toLowerCase();
  if (!VALID_SUITES.has(SUITE)) throw new Error(`Invalid SUITE '${SUITE}'`);
  const ITEMS = new Set((process.env.ITEMS || "").split(/[\s,]+/).filter(Boolean));
  const OFFSET = Math.max(0, Math.floor(Number(process.env.OFFSET ?? 0)));
  const LIMIT = Math.max(0, Math.floor(Number(process.env.LIMIT ?? 0)));
  const MAX_CALLS = Math.floor(numClamp("MAX_CALLS", 130, 1, 140));
  const MAX_USD = numClamp("MAX_USD", 18.0, 0.01, 25.0);
  const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(repo, ".work"));
  const OUT_DIR = path.resolve(process.env.OUT_DIR || path.join(WORK_DIR, "nb3-assets"));
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
  const T = path.join(TILES_DIR, "tiles");
  const MOCK = process.env.PIPELINE_MOCK === "1";

  const relOut = path.relative(T, OUT_DIR);
  if (!relOut || (!relOut.startsWith("..") && !path.isAbsolute(relOut))) {
    throw new Error(`Refusing OUT_DIR inside TILES_DIR/tiles (${OUT_DIR})`);
  }

  const spec = JSON.parse(fs.readFileSync(path.join(here, "assets-spec.json"), "utf8"));
  const refPath = path.join(repo, spec.reference.path);
  const refBuf = fs.readFileSync(refPath);
  const refSha = crypto.createHash("sha256").update(refBuf).digest("hex");
  if (spec.reference?.sha256 && refSha !== spec.reference.sha256) {
    throw new Error(`Style reference sha256 mismatch: expected ${spec.reference.sha256}, got ${refSha}`);
  }
  const cellAreaMap = loadCellAreaMap();

  const wantSuite = (k) => SUITE === "all" || SUITE === k;
  const keepItem = (id) => !ITEMS.size || ITEMS.has(id);

  const planned = [];
  if (wantSuite("sprites")) {
    for (const s of spec.sprites) if (keepItem(s.id)) planned.push({ group: "sprite", item: s, calls: s.panels ? s.panels.length : 1, res: s.resolution || "2K" });
    for (const h of spec.headingSheets) if (keepItem(h.id)) planned.push({ group: "heading", item: h, calls: h.groups.length * 2, res: "2K" });
  }
  if (wantSuite("ui")) {
    for (const u of spec.ui) if (keepItem(u.id)) planned.push({ group: "ui", item: u, calls: 1, res: u.resolution || "1K" });
  }
  if (wantSuite("landmarks")) {
    for (const lm of spec.landmarks) if (keepItem(lm.slug)) planned.push({ group: "landmark", item: lm, calls: 3, res: "1K" });
  }
  if (wantSuite("cutouts")) {
    for (const cut of spec.cutouts) if (keepItem(cut.slug)) planned.push({ group: "cutout", item: cut, calls: 1, res: "1K" });
  }
  const sliced = LIMIT > 0 ? planned.slice(OFFSET, OFFSET + LIMIT) : planned.slice(OFFSET);

  const estCalls = sliced.reduce((a, p) => a + p.calls, 0);
  const estUsd = +sliced.reduce((a, p) => a + p.calls * estimateGeminiUsd(null, { resolution: p.res }), 0).toFixed(4);
  const estUsdConservative = +(estUsd * COST_HEADROOM).toFixed(4);
  console.log(`NB3 Assets [${SUITE}]: ${sliced.length} items (offset=${OFFSET}${LIMIT ? `, limit=${LIMIT}` : ""}), ${estCalls} planned API calls (cap ${MAX_CALLS}), est ~$${estUsd.toFixed(2)} nominal / ~$${estUsdConservative.toFixed(2)} buffered (cap $${MAX_USD.toFixed(2)})`);
  if (estCalls > MAX_CALLS) {
    throw new Error(`Planned calls (${estCalls}) exceed MAX_CALLS (${MAX_CALLS}); slice with OFFSET/LIMIT or raise MAX_CALLS`);
  }
  if (estUsdConservative > MAX_USD) {
    throw new Error(`Planned buffered USD ($${estUsdConservative.toFixed(2)}) exceeds MAX_USD ($${MAX_USD.toFixed(2)}); slice with OFFSET/LIMIT or raise MAX_USD`);
  }
  if (PLAN) return;

  let renderer = null;
  let geminiBase = process.env.GEMINI_BASE_URL || "https://generativelanguage.googleapis.com";
  let apiKey = process.env.GEMINI_API_KEY || "";
  if (MOCK) {
    const { startRenderer } = await import("./mock.mjs");
    renderer = await startRenderer({ requestCap: 0 });
    geminiBase = renderer.geminiBase;
    apiKey = "mock-gemini-key";
  } else if (!apiKey) {
    throw new Error("GEMINI_API_KEY is required when PIPELINE_MOCK != 1");
  }

  fs.mkdirSync(OUT_DIR, { recursive: true });
  const results = [];
  let calls = 0;
  let spentUsd = 0;

  const tryCall = async (label, opts) => {
    const nextEst = estimateGeminiUsd(null, { resolution: opts.resolution || "2K" });
    const reserveEst = +(nextEst * COST_HEADROOM).toFixed(4);
    if (calls + 1 > MAX_CALLS) throw new Error(`MAX_CALLS (${MAX_CALLS}) reached before ${label}`);
    if (spentUsd + reserveEst > MAX_USD) {
      throw new Error(`MAX_USD ($${MAX_USD.toFixed(2)}) reached before ${label} (spent $${spentUsd.toFixed(4)} + reserve $${reserveEst.toFixed(4)})`);
    }
    const res = await callGeminiAsset(geminiBase, apiKey, opts);
    calls++;
    spentUsd += res.costUsd;
    console.log(`  [${calls}] ${label}: $${res.costUsd.toFixed(4)} (total $${spentUsd.toFixed(4)})`);
    if (spentUsd > MAX_USD) {
      throw new Error(`MAX_USD ($${MAX_USD.toFixed(2)}) exceeded after ${label} ($${spentUsd.toFixed(4)})`);
    }
    return res;
  };

  try {
    for (const p of sliced) {
      if (p.group === "sprite") {
        const s = p.item;
        const outDir = path.join(OUT_DIR, "sprites");
        fs.mkdirSync(outDir, { recursive: true });
        if (s.panels) {
          const fullW = s.cols * s.cellPx, fullH = s.rows * s.cellPx;
          const composite = Buffer.alloc(fullW * fullH * 4);
          for (const panel of s.panels) {
            const res = await tryCall(`${s.id}-panel-${panel.colOffset}`, {
              text: panel.prompt,
              inputs: [{ mimeType: "image/png", buf: refBuf }],
              resolution: s.resolution || "2K",
              background: "TRANSPARENT",
              mimeType: "image/png",
              thinkingLevel: "MEDIUM",
            });
            const pw = panel.cols * s.cellPx, ph = panel.rows * s.cellPx;
            const { png } = await finalizeSpriteSheet(res.imageBuf, { width: pw, height: ph, palettePng: false });
            const rawPanel = await sharp(png).ensureAlpha().raw().toBuffer();
            for (let y = 0; y < ph; y++) {
              const dstOff = (y * fullW + panel.colOffset * s.cellPx) * 4;
              rawPanel.copy(composite, dstOff, y * pw * 4, (y + 1) * pw * 4);
            }
          }
          const finalPng = await sharp(composite, { raw: { width: fullW, height: fullH, channels: 4 } }).png({ compressionLevel: 9 }).toBuffer();
          fs.writeFileSync(path.join(outDir, s.file), finalPng);
          if (s.lowFile) {
            await sharp(finalPng).resize(fullW / 2, fullH / 2, { kernel: sharp.kernel.lanczos3 }).png({ palette: true, compressionLevel: 9 }).toFile(path.join(outDir, s.lowFile));
          }
          results.push({ id: s.id, file: `sprites/${s.file}`, bytes: finalPng.length });
        } else {
          const res = await tryCall(s.id, {
            text: s.prompt,
            inputs: [{ mimeType: "image/png", buf: refBuf }],
            resolution: s.resolution || "2K",
            background: "TRANSPARENT",
            mimeType: "image/png",
            thinkingLevel: "MEDIUM",
          });
          const fullW = s.cols * s.cellPx, fullH = s.rows * s.cellPx;
          const { png, bytes } = await finalizeSpriteSheet(res.imageBuf, { width: fullW, height: fullH, palettePng: Boolean(s.palettePng), maxBytes: s.maxBytes || null });
          fs.writeFileSync(path.join(outDir, s.file), png);
          if (s.lowFile) {
            await sharp(png).resize(fullW / 2, fullH / 2, { kernel: sharp.kernel.lanczos3 }).png({ palette: true, compressionLevel: 9 }).toFile(path.join(outDir, s.lowFile));
          }
          results.push({ id: s.id, file: `sprites/${s.file}`, bytes });
        }
      } else if (p.group === "heading") {
        const h = p.item;
        const outDir = path.join(OUT_DIR, "sprites");
        fs.mkdirSync(outDir, { recursive: true });
        const cols = h.groups.length;
        const headingRows = 8;
        const fullW = cols * h.cellPx;
        const fullNoShadowH = headingRows * h.cellPx;
        const baseRgba = Buffer.alloc(fullW * fullNoShadowH * 4);

        for (let col = 0; col < cols; col++) {
          const g = h.groups[col];
          for (let quad = 0; quad < 2; quad++) {
            const subNames = HEADING_NAMES.slice(quad * 4, quad * 4 + 4);
            const prompt = `Generate ONE crisp 2 columns by 2 rows square sprite sheet (4 equal square cells in reading order, completely transparent background, no grid lines or labels) in the hand-drawn #3a2a20 ink-and-watercolor aesthetic of the style reference, showing the SAME ${g.desc} viewed from a consistent high 45-degree isometric camera in 4 screen directions, ZERO baked ground shadow: Top row (left, right) = ${subNames[0]}; ${subNames[1]}. Bottom row (left, right) = ${subNames[2]}; ${subNames[3]}. Keep silhouette scale, hull/fuselage colors, and terracotta accent identical across cells.`;
            const res = await tryCall(`${h.id}-${g.slug}-q${quad}`, {
              text: prompt,
              inputs: [{ mimeType: "image/png", buf: refBuf }],
              resolution: "2K",
              aspectRatio: "1:1",
              background: "TRANSPARENT",
              mimeType: "image/png",
              thinkingLevel: "MEDIUM",
            });
            const gridW = 2 * h.cellPx, gridH = 2 * h.cellPx;
            const { data } = await sharp(res.imageBuf).ensureAlpha().resize(gridW, gridH, { fit: "fill" }).raw().toBuffer({ resolveWithObject: true });
            for (let q = 0; q < 4; q++) {
              const dir = quad * 4 + q;
              const gx = (q % 2) * h.cellPx, gy = Math.floor(q / 2) * h.cellPx;
              for (let y = 0; y < h.cellPx; y++) {
                const sOff = ((gy + y) * gridW + gx) * 4;
                const dOff = ((dir * h.cellPx + y) * fullW + col * h.cellPx) * 4;
                data.copy(baseRgba, dOff, sOff, sOff + h.cellPx * 4);
              }
            }
          }
        }

        const totalRows = h.appendShadowRow ? headingRows + 1 : headingRows;
        const finalRgba = h.appendShadowRow
          ? await buildShadowRowFromHeadings(baseRgba, cols, headingRows, h.cellPx)
          : baseRgba;
        const fullH = totalRows * h.cellPx;
        const { png, bytes } = await finalizeSpriteSheet(
          await sharp(finalRgba, { raw: { width: fullW, height: fullH, channels: 4 } }).png().toBuffer(),
          { width: fullW, height: fullH, palettePng: false },
        );
        fs.writeFileSync(path.join(outDir, h.file), png);
        if (h.lowFile) {
          await sharp(png).resize(fullW / 2, fullH / 2, { kernel: sharp.kernel.lanczos3 }).png({ palette: true, compressionLevel: 9 }).toFile(path.join(outDir, h.lowFile));
        }
        results.push({ id: h.id, file: `sprites/${h.file}`, bytes, dims: `${fullW}x${fullH}` });
      } else if (p.group === "ui") {
        const u = p.item;
        const outDir = path.join(OUT_DIR, "ui");
        fs.mkdirSync(outDir, { recursive: true });
        if (u.kind === "svg" || u.kind === "favicon") {
          const res = await tryCall(`ui-${u.id}`, {
            text: u.prompt,
            task: "SVG_LAYERING",
            resolution: "1K",
            thinkingLevel: "MINIMAL",
          });
          let svgText = res.text || "";
          if (u.id === "compass") svgText = ensureCompassIds(svgText);
          const norm = normalizeSvg(svgText, {
            requiredIds: u.requiredIds || [],
            maxBytes: u.maxBytes || 3072,
            label: u.id,
          });
          fs.writeFileSync(path.join(outDir, u.out), norm.svg, "utf8");
          if (u.kind === "favicon") {
            const svgBuf = Buffer.from(norm.svg, "utf8");
            for (const [name, px] of [["apple-touch-icon.png", 180], ["icon-192.png", 192], ["icon-512.png", 512]]) {
              await sharp(svgBuf, { density: 576 }).resize(px, px).png({ compressionLevel: 9 }).toFile(path.join(outDir, name));
            }
            const safePx = Math.round(512 * 0.8);
            const pad = Math.floor((512 - safePx) / 2);
            const rem = 512 - safePx - pad;
            await sharp(svgBuf, { density: 576 })
              .resize(safePx, safePx)
              .extend({ top: pad, bottom: rem, left: pad, right: rem, background: { r: 245, g: 241, b: 230, alpha: 1 } })
              .png({ compressionLevel: 9 })
              .toFile(path.join(outDir, "icon-maskable-512.png"));
          }
          results.push({ id: u.id, file: `ui/${u.out}`, bytes: norm.bytes });
        } else if (u.kind === "og") {
          const res = await tryCall("ui-og-image", {
            text: u.prompt,
            inputs: [{ mimeType: "image/png", buf: refBuf }],
            resolution: u.resolution || "2K",
            aspectRatio: u.aspectRatio || "16:9",
            thinkingLevel: "MEDIUM",
          });
          const jpg = await sharp(res.imageBuf)
            .resize(u.width, u.height, { fit: "cover" })
            .jpeg({ quality: 90, progressive: true })
            .toBuffer();
          fs.writeFileSync(path.join(outDir, u.out), jpg);
          results.push({ id: u.id, file: `ui/${u.out}`, bytes: jpg.length });
        }
      } else if (p.group === "landmark") {
        const lm = p.item;
        const outDir = path.join(OUT_DIR, "landmarks", lm.slug);
        fs.mkdirSync(outDir, { recursive: true });
        const cropWebp = findStitchedCell(T, cellAreaMap, lm.cell);
        const inputs = cropWebp
          ? [{ mimeType: "image/png", buf: await sharp(cropWebp).png().toBuffer() }, { mimeType: "image/png", buf: refBuf }]
          : [{ mimeType: "image/png", buf: refBuf }];

        const r0 = await tryCall(`lm-${lm.slug}-L0`, {
          text: `Storybook sky & distant coastal atmospheric horizon background layer (Layer 0) for ${lm.name} in Itanhaém Brazil: soft warm coastal morning/afternoon sky gradient, wispy tropical clouds, distant forested Serra do Mar hills in muted slate-green, matching the watercolor style reference. Foreground empty.`,
          inputs,
          resolution: "1K",
          aspectRatio: "4:3",
          thinkingLevel: "MINIMAL",
        });
        const r1 = await tryCall(`lm-${lm.slug}-L1`, {
          text: `Midground coastal plaza, swaying tropical trees, tiled roofs, and gentle waves layer (Layer 1) on a completely transparent upper sky background for ${lm.name} in Itanhaém Brazil, matching the #3a2a20 ink-and-watercolor aesthetic.`,
          inputs,
          resolution: "1K",
          aspectRatio: "4:3",
          background: "TRANSPARENT",
          mimeType: "image/png",
          thinkingLevel: "MEDIUM",
        });
        const r2 = await tryCall(`lm-${lm.slug}-L2`, {
          text: `Isolated hero foreground subject (Layer 2) on a completely transparent background for ${lm.name}: ${lm.desc}, drawn with crisp #3a2a20 dark brown ink lines, sunlit cream walls, terracotta accents, zero sky or distant backdrop.`,
          inputs,
          resolution: "1K",
          aspectRatio: "4:3",
          background: "TRANSPARENT",
          mimeType: "image/png",
          thinkingLevel: "HIGH",
        });

        await sharp(r0.imageBuf).removeAlpha().resize(512, 384, { fit: "cover" }).webp({ quality: 84 }).toFile(path.join(outDir, "L0.webp"));
        await sharp(r1.imageBuf).ensureAlpha().resize(512, 384, { fit: "cover" }).webp({ quality: 86, alphaQuality: 95 }).toFile(path.join(outDir, "L1.webp"));
        await sharp(r2.imageBuf).ensureAlpha().resize(512, 384, { fit: "cover" }).webp({ quality: 88, alphaQuality: 100 }).toFile(path.join(outDir, "L2.webp"));

        // Composite hero thumbnail (40x40)
        const [l0Raw, l1Png, l2Png] = await Promise.all([
          sharp(path.join(outDir, "L0.webp")).png().toBuffer(),
          sharp(path.join(outDir, "L1.webp")).png().toBuffer(),
          sharp(path.join(outDir, "L2.webp")).png().toBuffer(),
        ]);
        const comp = await sharp(l0Raw).composite([{ input: l1Png }, { input: l2Png }]).png().toBuffer();
        await sharp(comp).resize(40, 40, { fit: "cover" }).webp({ quality: 82 }).toFile(path.join(outDir, "thumb.webp"));
        results.push({ id: lm.slug, osm: lm.id, stitchedSeed: Boolean(cropWebp), dir: `landmarks/${lm.slug}` });
      } else if (p.group === "cutout") {
        const cut = p.item;
        const outDir = path.join(OUT_DIR, "cutouts");
        fs.mkdirSync(outDir, { recursive: true });
        const rCut = await tryCall(`cutout-${cut.slug}`, {
          text: `Isolated single storybook isometric editorial cutout vignette on a completely transparent background: ${cut.desc}, rendered in #3a2a20 dark brown ink outlines and warm watercolor fills matching the style reference. No frame, border, or text.`,
          inputs: [{ mimeType: "image/png", buf: refBuf }],
          resolution: "1K",
          background: "TRANSPARENT",
          mimeType: "image/png",
          thinkingLevel: "MEDIUM",
        });
        const cutPath = path.join(outDir, `${cut.slug}.webp`);
        const thumbPath = path.join(outDir, `${cut.slug}-thumb.webp`);
        await sharp(rCut.imageBuf).ensureAlpha().resize(512, 512, { fit: "contain", background: { r: 0, g: 0, b: 0, alpha: 0 } }).webp({ quality: 88, alphaQuality: 100 }).toFile(cutPath);
        await sharp(rCut.imageBuf).ensureAlpha().resize(40, 40, { fit: "contain", background: { r: 0, g: 0, b: 0, alpha: 0 } }).webp({ quality: 82, alphaQuality: 95 }).toFile(thumbPath);
        results.push({ id: cut.slug, file: `cutouts/${cut.slug}.webp`, thumb: `cutouts/${cut.slug}-thumb.webp` });
      }
    }

    const summary = {
      suite: SUITE,
      calls,
      cost_usd: +spentUsd.toFixed(4),
      ts: new Date().toISOString(),
      results,
    };
    fs.writeFileSync(path.join(OUT_DIR, "manifest.json"), JSON.stringify(summary, null, 2) + "\n");
    console.log(`NB3 Assets [${SUITE}] complete: ${results.length} assets, ${calls} calls, $${spentUsd.toFixed(4)} USD -> ${OUT_DIR}`);
  } finally {
    if (renderer) await renderer.close();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
