// Bounded Nano Banana 3 validation spike runner (#259).
// Tests 4K/2K UPSCALE, MASK inpainting + sharp 0.00 MAD lock, 2x2 2K perception (normal + seg
// -> 256x256 VP8L aux bytes), transparent RGBA sprite/sticker + SVG_LAYERING compass, and an
// optional transient 2x2 2048x2048 Centro render for 192 px (64 px margin + 128 px seam overlap) border-lock A/B comparison.
//
// Guardrails (ADR-001):
// - Raw Google 3D renders exist only inside WORK_DIR/raw and are deleted in `finally`.
// - Hard-clamped caps: MAX_SPIKE_CALLS <= 20, MAX_SPIKE_USD <= 5.0 (default 3.5).
// - Outputs (stylized images + report.md + report.json) go ONLY to OUT_DIR, never TILES_DIR/tiles.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { overlapMad } from "./seams.mjs";
import {
  NB3_MODEL,
  MACRO_BORDER_LOCK_PX,
  buildGeminiRequest,
  estimateGeminiUsd,
  compositeMask,
  buildCheckerboardMask,
  macro2x2Camera,
  sliceMacro2x2,
} from "./gemini-nb3.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");

const MOCK = process.env.PIPELINE_MOCK === "1";
const SPIKE_GROUPS = new Set(["upscale", "mask", "perception", "assets"]);
const requestedSpikes = (() => {
  const raw = (process.env.SPIKES || "all").trim().toLowerCase();
  if (!raw || raw === "all") return new Set(SPIKE_GROUPS);
  const parts = raw.split(/[\s,]+/).filter(Boolean);
  for (const p of parts) {
    if (!SPIKE_GROUPS.has(p)) {
      throw new Error(`Unknown SPIKES entry "${p}" (use all, upscale, mask, perception, assets)`);
    }
  }
  return new Set(parts);
})();

const clampNum = (envName, def, min, max) => {
  const v = Number(process.env[envName] ?? def);
  if (!Number.isFinite(v) || v < min) throw new Error(`${envName} must be >= ${min}`);
  return Math.min(max, v);
};
const MAX_SPIKE_CALLS = Math.floor(clampNum("MAX_SPIKE_CALLS", 20, 1, 20));
const MAX_SPIKE_USD = clampNum("MAX_SPIKE_USD", 3.5, 0, 5.0);
const INCLUDE_RENDER = process.env.INCLUDE_RENDER === "1" || process.env.INCLUDE_RENDER === "true";

const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(repo, ".work"));
const OUT_DIR = path.resolve(process.env.OUT_DIR || path.join(WORK_DIR, "nb3-spike-out"));
const T = path.join(TILES_DIR, "tiles");
const RAW = path.join(WORK_DIR, "raw");

const GEMINI_KEY = process.env.GEMINI_API_KEY || "";
const GOOGLE_KEY = process.env.GOOGLE_MAPS_API_KEY || "";
const mask = (s) => {
  let t = String(s ?? "");
  for (const k of [GEMINI_KEY, GOOGLE_KEY]) if (k) t = t.split(k).join("***");
  return t.replace(/([?&]key=)[^&\s"']+/gi, "$1***");
};
const log = (...a) => console.log(mask(a.join(" ")));

const relOut = path.relative(T, OUT_DIR);
if (!relOut || (!relOut.startsWith("..") && !path.isAbsolute(relOut))) {
  throw new Error(`Refusing OUT_DIR inside TILES_DIR/tiles (${OUT_DIR})`);
}
if (!MOCK) {
  if (!GEMINI_KEY) throw new Error("GEMINI_API_KEY is required when PIPELINE_MOCK != 1");
  if (INCLUDE_RENDER && !GOOGLE_KEY) throw new Error("GOOGLE_MAPS_API_KEY is required when INCLUDE_RENDER=1");
}

function listWebps(dir) {
  const out = [];
  if (!fs.existsSync(dir)) return out;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) out.push(...listWebps(p));
    else if (ent.isFile() && ent.name.endsWith(".webp")) out.push(p);
  }
  return out.sort();
}

async function syntheticCorePng(seed = 1, size = 896) {
  const buf = Buffer.alloc(size * size * 3);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const k = (y * size + x) * 3;
      const band = y > size * 0.65;
      buf[k] = band ? 36 : Math.round(140 + 50 * Math.sin((x + seed * 31) / 37));
      buf[k + 1] = band ? 147 : Math.round(150 + 45 * Math.cos((y + seed * 19) / 29));
      buf[k + 2] = band ? 145 : Math.round(105 + 35 * Math.sin((x + y) / 43));
    }
  }
  return sharp(buf, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer();
}

async function loadCanonicalFrames() {
  const stitchedDir = path.join(T, "stitched");
  const all = listWebps(stitchedDir);
  const detailAll = all.filter((f) => !f.includes(`${path.sep}base${path.sep}`));
  const baseAll = all.filter((f) => f.includes(`${path.sep}base${path.sep}`));

  const pickFile = (preferred, list) => preferred.find((p) => fs.existsSync(p)) || list[0] || null;
  const detailFile = pickFile([path.join(stitchedDir, "centro", "x0_y0.webp")], detailAll);
  const beachFile = pickFile(
    [path.join(stitchedDir, "sonhos-boca", "x3_y-5.webp"), path.join(stitchedDir, "centro", "x0_y0.webp")],
    detailAll,
  );
  const baseFile = pickFile([path.join(stitchedDir, "base", "b0_0.webp")], baseAll);

  const toPng = async (file, seed) => {
    if (file) return sharp(fs.readFileSync(file)).png().toBuffer();
    if (!MOCK) throw new Error(`Missing canonical stitched frame in ${stitchedDir} (run sourcesync pull --only stitched)`);
    return syntheticCorePng(seed, 896);
  };

  return {
    detailLabel: detailFile ? path.relative(T, detailFile) : "synthetic/detail-896",
    beachLabel: beachFile ? path.relative(T, beachFile) : "synthetic/beach-896",
    baseLabel: baseFile ? path.relative(T, baseFile) : "synthetic/base-896",
    detailPng: await toPng(detailFile, 1),
    beachPng: await toPng(beachFile, 2),
    basePng: await toPng(baseFile, 3),
  };
}

async function makeRectMaskPng(width, height, rect) {
  const raw = Buffer.alloc(width * height, 0);
  const x0 = Math.max(0, rect.x0), x1 = Math.min(width, rect.x1);
  const y0 = Math.max(0, rect.y0), y1 = Math.min(height, rect.y1);
  for (let y = y0; y < y1; y++) {
    raw.fill(255, y * width + x0, y * width + x1);
  }
  return sharp(raw, { raw: { width, height, channels: 1 } }).png().toBuffer();
}

async function measureUnmaskedMad(baseBuf, outBuf, maskBuf, width, height) {
  const [b, o, m] = await Promise.all([
    sharp(baseBuf).removeAlpha().resize(width, height, { fit: "fill" }).raw().toBuffer(),
    sharp(outBuf).removeAlpha().resize(width, height, { fit: "fill" }).raw().toBuffer(),
    sharp(maskBuf).resize(width, height, { fit: "fill" }).greyscale().raw().toBuffer(),
  ]);
  let sum = 0;
  let count = 0;
  for (let p = 0; p < m.length; p++) {
    if (m[p] <= 127) {
      const k = p * 3;
      sum += Math.abs(b[k] - o[k]) + Math.abs(b[k + 1] - o[k + 1]) + Math.abs(b[k + 2] - o[k + 2]);
      count += 3;
    }
  }
  return count ? +(sum / count).toFixed(4) : 0;
}

async function packAuxVp8l(normalBuf, segBuf) {
  const S = 256;
  const [normRaw, segRaw] = await Promise.all([
    sharp(normalBuf).removeAlpha().resize(S, S, { fit: "fill" }).raw().toBuffer(),
    sharp(segBuf).removeAlpha().resize(S, S, { fit: "fill" }).raw().toBuffer(),
  ]);
  const rgba = Buffer.alloc(S * S * 4);
  for (let p = 0; p < S * S; p++) {
    const k = p * 3;
    const q = p * 4;
    const r = normRaw[k] & 0xfe;
    const g = normRaw[k + 1] & 0xfe;
    const cls = Math.min(7, segRaw[k] >> 5);
    const rough = Math.min(7, segRaw[k + 1] >> 5);
    const puddle = segRaw[k + 2] > 170 ? 1 : 0;
    const glass = segRaw[k] > 200 && segRaw[k + 2] > 180 ? 1 : 0;
    rgba[q] = r;
    rgba[q + 1] = g;
    rgba[q + 2] = (cls << 5) | (rough << 2) | (puddle << 1) | glass;
    rgba[q + 3] = 255;
  }
  const webp = await sharp(rgba, { raw: { width: S, height: S, channels: 4 } })
    .webp({ lossless: true, effort: 6 })
    .toBuffer();
  const chunk = webp.subarray(12, 16).toString("ascii");
  return { webp, chunk, bytes: webp.length, kb: +(webp.length / 1024).toFixed(2) };
}

function extractGeminiResponse(json) {
  const parts = json?.candidates?.[0]?.content?.parts || [];
  let imageBuf = null;
  let imageMime = null;
  const texts = [];
  for (const p of parts) {
    if (typeof p.text === "string") texts.push(p.text);
    const inline = p.inlineData || p.inline_data;
    if (inline?.data) {
      const mime = inline.mimeType || inline.mime_type || "image/png";
      if (mime === "image/svg+xml") {
        texts.push(Buffer.from(inline.data, "base64").toString("utf8"));
      } else if (!imageBuf) {
        imageBuf = Buffer.from(inline.data, "base64");
        imageMime = mime;
      }
    }
  }
  return { imageBuf, imageMime, text: texts.join("\n"), usageMetadata: json?.usageMetadata || null };
}

async function runSpike() {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  let geminiBase = (process.env.GEMINI_BASE_URL || "https://generativelanguage.googleapis.com").replace(/\/+$/, "");
  let renderer = null;

  const state = {
    calls: 0,
    spentUsd: 0,
    googleRequests: 0,
    results: [],
  };

  const invokeGemini = async (name, reqOpts) => {
    if (state.calls >= MAX_SPIKE_CALLS) {
      log(`[skip] ${name}: reached MAX_SPIKE_CALLS (${MAX_SPIKE_CALLS})`);
      state.results.push({ name, skipped: "max_calls" });
      return null;
    }
    const estFloor = estimateGeminiUsd(null, { resolution: reqOpts.resolution || "1K", batch: false, imageCount: 1 });
    if (state.spentUsd + estFloor > MAX_SPIKE_USD) {
      log(`[skip] ${name}: would exceed MAX_SPIKE_USD ($${MAX_SPIKE_USD.toFixed(2)})`);
      state.results.push({ name, skipped: "max_usd" });
      return null;
    }

    const body = buildGeminiRequest({ model: NB3_MODEL, ...reqOpts });
    state.calls++;
    const t0 = Date.now();
    const timeoutMs = reqOpts.task === "UPSCALE" || reqOpts.task === "SVG_LAYERING" ? 300_000 : 180_000;
    const resp = await fetch(`${geminiBase}/v1beta/models/${encodeURIComponent(NB3_MODEL)}:generateContent`, {
      method: "POST",
      headers: {
        "x-goog-api-key": GEMINI_KEY || "mock-key",
        "Content-Type": "application/json",
      },
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(timeoutMs),
    });
    const text = await resp.text().catch(() => "");
    if (!resp.ok) {
      throw new Error(mask(`Gemini ${name} HTTP ${resp.status}: ${text.slice(0, 300)}`));
    }
    const json = JSON.parse(text);
    const parsed = extractGeminiResponse(json);
    const costUsd = estimateGeminiUsd(parsed.usageMetadata, {
      resolution: reqOpts.resolution || "1K",
      batch: false,
      imageCount: 1,
    });
    state.spentUsd = +(state.spentUsd + costUsd).toFixed(6);
    log(`  ${name}: ${Date.now() - t0} ms, $${costUsd.toFixed(4)} (cum $${state.spentUsd.toFixed(4)})`);
    return { ...parsed, costUsd, latencyMs: Date.now() - t0 };
  };

  let runError = null;
  try {
    if (MOCK || INCLUDE_RENDER) {
      const { startRenderer } = await import(MOCK ? "./mock.mjs" : "./render.mjs");
      renderer = await startRenderer({
        key: GOOGLE_KEY || "mock-google-key",
        maxSse: 8,
        requestCap: 25000,
        framePx: INCLUDE_RENDER ? 2048 : 1024,
        log,
      });
      if (MOCK) geminiBase = renderer.geminiBase;
    }

    const frames = await loadCanonicalFrames();

    // 1. UPSCALE spike (0 Google pixels)
    if (requestedSpikes.has("upscale")) {
      const upDir = path.join(OUT_DIR, "upscale");
      fs.mkdirSync(upDir, { recursive: true });

      const r4k = await invokeGemini("upscale-detail-4k", {
        inputs: [{ mimeType: "image/png", buf: frames.detailPng }],
        task: "UPSCALE",
        resolution: "4K",
      });
      if (r4k?.imageBuf) {
        const outPath = path.join(upDir, "detail-4k.png");
        const meta = await sharp(r4k.imageBuf).metadata();
        fs.writeFileSync(outPath, r4k.imageBuf);
        state.results.push({
          name: "upscale-detail-4k",
          source: frames.detailLabel,
          resolution: "4K",
          task: "UPSCALE",
          costUsd: r4k.costUsd,
          usageMetadata: r4k.usageMetadata,
          dimensions: `${meta.width}x${meta.height}`,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      const r2k = await invokeGemini("upscale-base-2k", {
        inputs: [{ mimeType: "image/png", buf: frames.basePng }],
        task: "UPSCALE",
        resolution: "2K",
      });
      if (r2k?.imageBuf) {
        const outPath = path.join(upDir, "base-2k.png");
        const meta = await sharp(r2k.imageBuf).metadata();
        fs.writeFileSync(outPath, r2k.imageBuf);
        state.results.push({
          name: "upscale-base-2k",
          source: frames.baseLabel,
          resolution: "2K",
          task: "UPSCALE",
          costUsd: r2k.costUsd,
          usageMetadata: r2k.usageMetadata,
          dimensions: `${meta.width}x${meta.height}`,
          output: path.relative(OUT_DIR, outPath),
        });
      }
    }

    // 2. MASK spike (beach-umbrella scrub + x3_y-5 seam patch + optional 2x2 2048x2048 render border-lock A/B)
    if (requestedSpikes.has("mask")) {
      const maskDir = path.join(OUT_DIR, "mask");
      fs.mkdirSync(maskDir, { recursive: true });

      const beach1024 = await sharp(frames.beachPng).resize(1024, 1024, { fit: "fill" }).png().toBuffer();
      const beachMask = await makeRectMaskPng(1024, 1024, { x0: 256, y0: 540, x1: 768, y1: 860 });
      const rBeach = await invokeGemini("mask-beach-umbrella-scrub", {
        text: "Remove beach umbrellas and loungers inside the white mask region, filling smoothly with warm golden sand (#fad48d) matching the surrounding shoreline illustration. Keep everything outside the mask unchanged.",
        inputs: [
          { mimeType: "image/png", buf: beach1024, referenceType: "BASE_IMAGE" },
          { mimeType: "image/png", buf: beachMask, referenceType: "MASK" },
        ],
        resolution: "1K",
        thinkingLevel: "MINIMAL",
      });
      if (rBeach?.imageBuf) {
        const comp = await compositeMask(beach1024, rBeach.imageBuf, beachMask, { width: 1024, height: 1024 });
        const unmaskedMad = await measureUnmaskedMad(beach1024, comp, beachMask, 1024, 1024);
        if (unmaskedMad !== 0) throw new Error(`mask-beach-umbrella-scrub unmasked MAD ${unmaskedMad} != 0`);
        const outPath = path.join(maskDir, "beach-scrub.png");
        fs.writeFileSync(outPath, comp);
        state.results.push({
          name: "mask-beach-umbrella-scrub",
          source: frames.beachLabel,
          resolution: "1K",
          thinkingLevel: "MINIMAL",
          costUsd: rBeach.costUsd,
          usageMetadata: rBeach.usageMetadata,
          unmaskedMad,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      const seamMask = await makeRectMaskPng(1024, 1024, { x0: 0, y0: 448, x1: 1024, y1: 576 });
      const rSeam = await invokeGemini("mask-x3_y-5-seam-patch", {
        text: "Blend and repair the illustrated street, roofs, and greenery smoothly across the horizontal white mask strip in this 1024x1024 coastal tile so there is zero seam line.",
        inputs: [
          { mimeType: "image/png", buf: beach1024, referenceType: "BASE_IMAGE" },
          { mimeType: "image/png", buf: seamMask, referenceType: "MASK" },
        ],
        resolution: "1K",
        thinkingLevel: "MINIMAL",
      });
      if (rSeam?.imageBuf) {
        const comp = await compositeMask(beach1024, rSeam.imageBuf, seamMask, { width: 1024, height: 1024 });
        const unmaskedMad = await measureUnmaskedMad(beach1024, comp, seamMask, 1024, 1024);
        if (unmaskedMad !== 0) throw new Error(`mask-x3_y-5-seam-patch unmasked MAD ${unmaskedMad} != 0`);
        const outPath = path.join(maskDir, "x3_y-5-seam-patch.png");
        fs.writeFileSync(outPath, comp);
        state.results.push({
          name: "mask-x3_y-5-seam-patch",
          source: frames.beachLabel,
          resolution: "1K",
          thinkingLevel: "MINIMAL",
          costUsd: rSeam.costUsd,
          usageMetadata: rSeam.usageMetadata,
          unmaskedMad,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      if (INCLUDE_RENDER && renderer) {
        fs.mkdirSync(RAW, { recursive: true });
        const rawFile = path.join(RAW, "centro-2x2.jpg");
        const cam = macro2x2Camera(0, 0);
        const rr = await renderer.render(0, 0, rawFile, cam);
        state.googleRequests += rr.googleRequests || 0;
        const rawPng = await sharp(rawFile).resize(2048, 2048, { fit: "fill" }).png().toBuffer();

        const refPath = path.join(repo, "docs", "research", "style", "reference-tile.png");
        const refBuf = fs.existsSync(refPath) ? fs.readFileSync(refPath) : frames.detailPng;

        // Variant A: unmasked 2x2 2K generation
        const rVarA = await invokeGemini("macro2x2-centro-unmasked-a", {
          text: "Redraw the first 2048x2048 aerial view as a cheerful hand-drawn isometric illustration matching the style reference. Omit temporary beach umbrellas and minor parked cars.",
          inputs: [
            { mimeType: "image/png", buf: rawPng },
            { mimeType: "image/png", buf: refBuf },
          ],
          resolution: "2K",
          thinkingLevel: "MEDIUM",
        });
        if (rVarA?.imageBuf) {
          const bufA = await sharp(rVarA.imageBuf).resize(2048, 2048, { fit: "fill" }).png().toBuffer();
          const outA = path.join(maskDir, "macro-2x2-a.png");
          fs.writeFileSync(outA, bufA);
          state.results.push({
            name: "macro2x2-centro-unmasked-a",
            resolution: "2K",
            thinkingLevel: "MEDIUM",
            costUsd: rVarA.costUsd,
            usageMetadata: rVarA.usageMetadata,
            output: path.relative(OUT_DIR, outA),
          });
        }

        // Variant B: border-locked 192px (64px margin + 128px seam overlap) MASK 2x2 2K generation + sliceMacro2x2 cross-seam check
        const borderMask = await buildCheckerboardMask({ left: true, top: true }, 2048, MACRO_BORDER_LOCK_PX);
        const lockBase = await sharp(frames.detailPng).resize(2048, 2048, { fit: "fill" }).png().toBuffer();
        const borderBase = await compositeMask(lockBase, rawPng, borderMask, { width: 2048, height: 2048 });
        const rVarB = await invokeGemini("macro2x2-centro-borderlock-b", {
          text: "Redraw the interior white-masked region of the aerial view in the exact isometric illustration style while preserving the locked outer 192px border seamlessly.",
          inputs: [
            { mimeType: "image/png", buf: borderBase, referenceType: "BASE_IMAGE" },
            { mimeType: "image/png", buf: borderMask, referenceType: "MASK" },
            { mimeType: "image/png", buf: refBuf },
          ],
          resolution: "2K",
          thinkingLevel: "MEDIUM",
        });
        if (rVarB?.imageBuf) {
          const compB = await compositeMask(borderBase, rVarB.imageBuf, borderMask, { width: 2048, height: 2048 });
          const unmaskedMad = await measureUnmaskedMad(borderBase, compB, borderMask, 2048, 2048);
          if (unmaskedMad !== 0) throw new Error(`macro2x2-centro-borderlock-b unmasked MAD ${unmaskedMad} != 0`);
          const slices = await sliceMacro2x2(compB);
          const [lockTlPng, tlOverlapMask] = await Promise.all([
            sharp(lockBase).extract({ left: 64, top: 64, width: 1024, height: 1024 }).png().toBuffer(),
            buildCheckerboardMask({ left: true, top: true }, 1024, 128),
          ]);
          const slicedBorderMad = await measureUnmaskedMad(lockTlPng, slices.tl, tlOverlapMask, 1024, 1024);
          if (slicedBorderMad !== 0) throw new Error(`macro2x2-centro-borderlock-b sliced border MAD ${slicedBorderMad} != 0`);
          const toRgb = async (b) => sharp(b).removeAlpha().resize(1024, 1024, { fit: "fill" }).raw().toBuffer();
          const [tlRgb, trRgb, blRgb, brRgb] = await Promise.all([
            toRgb(slices.tl), toRgb(slices.tr), toRgb(slices.bl), toRgb(slices.br),
          ]);
          const internalCrossSeamMad = +Math.max(
            overlapMad(trRgb, [{ di: -1, dj: 0, px: tlRgb }], 1) ?? 0,
            overlapMad(blRgb, [{ di: 0, dj: -1, px: tlRgb }], 1) ?? 0,
            overlapMad(brRgb, [{ di: -1, dj: 0, px: blRgb }, { di: 0, dj: -1, px: trRgb }], 1) ?? 0,
          ).toFixed(4);
          const outB = path.join(maskDir, "macro-2x2-b.png");
          fs.writeFileSync(outB, compB);
          state.results.push({
            name: "macro2x2-centro-borderlock-b",
            resolution: "2K",
            thinkingLevel: "MEDIUM",
            costUsd: rVarB.costUsd,
            usageMetadata: rVarB.usageMetadata,
            unmaskedMad,
            slicedBorderMad,
            internalCrossSeamMad,
            output: path.relative(OUT_DIR, outB),
          });
        }
      }
    }

    // 3. PERCEPTION spike (2x2 2K normal + seg MINIMAL/MEDIUM -> 256x256 VP8L aux)
    if (requestedSpikes.has("perception")) {
      const percDir = path.join(OUT_DIR, "perception");
      fs.mkdirSync(percDir, { recursive: true });
      const mosaic2k = await sharp(frames.detailPng).resize(2048, 2048, { fit: "fill" }).png().toBuffer();

      const rNormMin = await invokeGemini("perception-normal-2k-minimal", {
        text: "Generate a camera-space surface normal map of this 2048x2048 isometric illustration: flat horizontal streets/ground encoded as neutral normal, tilted roofs encoded in R (X) and G (Y) normal channels, crisp per-building planes.",
        inputs: [{ mimeType: "image/png", buf: mosaic2k }],
        resolution: "2K",
        thinkingLevel: "MINIMAL",
      });
      const rNormMed = await invokeGemini("perception-normal-2k-medium", {
        text: "Generate a camera-space surface normal map of this 2048x2048 isometric illustration: flat horizontal streets/ground encoded as neutral normal, tilted roofs encoded in R (X) and G (Y) normal channels, crisp per-building planes.",
        inputs: [{ mimeType: "image/png", buf: mosaic2k }],
        resolution: "2K",
        thinkingLevel: "MEDIUM",
      });
      const rSeg = await invokeGemini("perception-seg-2k-medium", {
        text: "Generate a flat solid-color semantic material segmentation map of this 2048x2048 isometric illustration separating sea/river water, sand/beach, dense tree canopy, asphalt roads, roofs, and window glass.",
        inputs: [{ mimeType: "image/png", buf: mosaic2k }],
        resolution: "2K",
        thinkingLevel: "MEDIUM",
      });

      for (const [label, res, thinking] of [
        ["perception-normal-2k-minimal", rNormMin, "MINIMAL"],
        ["perception-normal-2k-medium", rNormMed, "MEDIUM"],
        ["perception-seg-2k-medium", rSeg, "MEDIUM"],
      ]) {
        if (!res?.imageBuf) continue;
        const outPath = path.join(percDir, `${label}.png`);
        fs.writeFileSync(outPath, res.imageBuf);
        state.results.push({
          name: label,
          resolution: "2K",
          thinkingLevel: thinking,
          costUsd: res.costUsd,
          usageMetadata: res.usageMetadata,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      const normBuf = rNormMed?.imageBuf || rNormMin?.imageBuf;
      const segBuf = rSeg?.imageBuf;
      if (normBuf && segBuf) {
        const packed = await packAuxVp8l(normBuf, segBuf);
        if (packed.chunk !== "VP8L") throw new Error(`Expected VP8L lossless WebP chunk, got ${packed.chunk}`);
        const auxPath = path.join(percDir, "aux-test-256.webp");
        fs.writeFileSync(auxPath, packed.webp);
        state.results.push({
          name: "perception-aux-vp8l-256",
          vp8lChunk: packed.chunk,
          vp8lBytes: packed.bytes,
          vp8lKb: packed.kb,
          output: path.relative(OUT_DIR, auxPath),
        });
      }
    }

    // 4. ASSETS spike (beach sprite sheet + landmark sticker + SVG_LAYERING compass)
    if (requestedSpikes.has("assets")) {
      const assetDir = path.join(OUT_DIR, "assets");
      fs.mkdirSync(assetDir, { recursive: true });

      const rBeachSheet = await invokeGemini("assets-beach-sprite-sheet", {
        text: "Hand-drawn isometric 2D game sprite sheet of coastal beach props on a fully transparent background: colorful beach umbrellas, sun loungers, beach kiosks, surfboards, and tiny beachgoers arranged cleanly in a grid with crisp #3a2a20 dark brown ink outlines and warm #fad48d/#c8693d palette. No text or grid lines.",
        resolution: "2K",
        background: "TRANSPARENT",
        mimeType: "image/png",
        thinkingLevel: "MEDIUM",
      });
      if (rBeachSheet?.imageBuf) {
        const meta = await sharp(rBeachSheet.imageBuf).metadata();
        const outPath = path.join(assetDir, "beach-sheet.png");
        fs.writeFileSync(outPath, rBeachSheet.imageBuf);
        state.results.push({
          name: "assets-beach-sprite-sheet",
          resolution: "2K",
          background: "TRANSPARENT",
          channels: meta.channels,
          costUsd: rBeachSheet.costUsd,
          usageMetadata: rBeachSheet.usageMetadata,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      const rSticker = await invokeGemini("assets-landmark-sticker", {
        text: "Isolated isometric hand-drawn storybook illustration sticker of a historic Brazilian colonial church (Igreja Matriz de Sant'Ana) on a transparent background, terracotta roof (#c8693d), whitewashed walls (#f3e6c8), dark brown ink outlines (#3a2a20). No text.",
        resolution: "1K",
        background: "TRANSPARENT",
        mimeType: "image/png",
        thinkingLevel: "MEDIUM",
      });
      if (rSticker?.imageBuf) {
        const meta = await sharp(rSticker.imageBuf).metadata();
        const outPath = path.join(assetDir, "landmark-sticker.png");
        fs.writeFileSync(outPath, rSticker.imageBuf);
        state.results.push({
          name: "assets-landmark-sticker",
          resolution: "1K",
          background: "TRANSPARENT",
          channels: meta.channels,
          costUsd: rSticker.costUsd,
          usageMetadata: rSticker.usageMetadata,
          output: path.relative(OUT_DIR, outPath),
        });
      }

      const rCompass = await invokeGemini("assets-svg-compass", {
        text: "Generate a clean minimal nautical compass rose icon pointing 30 degrees right of vertical using pure vector SVG paths with dark brown #3a2a20 ink strokes and warm gold #fad48d accent. No embedded raster images.",
        task: "SVG_LAYERING",
        resolution: "1K",
        thinkingLevel: "MINIMAL",
      });
      if (rCompass) {
        const svgMatch = /<svg[\s\S]*<\/svg>/i.exec(rCompass.text || "");
        const svg = svgMatch ? svgMatch[0] : (rCompass.text || "").trim();
        if (!svg.includes("<svg")) {
          throw new Error("assets-svg-compass: SVG_LAYERING returned no <svg> markup");
        }
        if (svg.includes("data:image/")) {
          throw new Error("assets-svg-compass: SVG contains embedded data:image/ raster");
        }
        const outPath = path.join(assetDir, "compass.svg");
        fs.writeFileSync(outPath, svg + "\n", "utf8");
        state.results.push({
          name: "assets-svg-compass",
          task: "SVG_LAYERING",
          resolution: "1K",
          vectorOnly: !svg.includes("data:image/"),
          svgBytes: Buffer.byteLength(svg, "utf8"),
          costUsd: rCompass.costUsd,
          usageMetadata: rCompass.usageMetadata,
          output: path.relative(OUT_DIR, outPath),
        });
      }
    }
  } catch (e) {
    runError = e;
  } finally {
    try {
      if (renderer) await renderer.close();
    } catch (closeErr) {
      if (!runError) runError = closeErr;
    }
    fs.rmSync(RAW, { recursive: true, force: true });

    const errorMsg = runError ? mask(runError?.message || String(runError)) : null;
    const reportJson = {
      ok: !runError,
      ...(errorMsg ? { error: errorMsg } : {}),
      model: NB3_MODEL,
      mock: MOCK,
      spikes: [...requestedSpikes],
      includeRender: INCLUDE_RENDER,
      caps: { maxCalls: MAX_SPIKE_CALLS, maxUsd: MAX_SPIKE_USD },
      totals: {
        calls: state.calls,
        spentUsd: +state.spentUsd.toFixed(6),
        googleRequests: state.googleRequests,
        rawCleaned: !fs.existsSync(RAW),
      },
      results: state.results,
    };
    const jsonText = mask(JSON.stringify(reportJson, null, 2) + "\n");
    fs.writeFileSync(path.join(OUT_DIR, "report.json"), jsonText);

    const lines = [
      `# Nano Banana 3 Validation Spike (${MOCK ? "MOCK" : "LIVE"})${runError ? " — FAILED" : ""}`,
      "",
      `- Status: ${runError ? `FAILED (${errorMsg})` : "PASS"}`,
      `- Model: \`${NB3_MODEL}\``,
      `- Calls: ${state.calls} / ${MAX_SPIKE_CALLS} max`,
      `- Total USD: $${state.spentUsd.toFixed(4)} / $${MAX_SPIKE_USD.toFixed(2)} cap`,
      `- Google 3D tile requests: ${state.googleRequests} (transient raw dir cleaned: ${!fs.existsSync(RAW)})`,
      "",
      "| Spike | Res / Mode | Tokens (prompt/thoughts/total) | USD | Key Metric |",
      "|---|---|---|---:|---|",
    ];
    for (const r of state.results) {
      if (r.skipped) {
        lines.push(`| \`${r.name}\` | skipped (${r.skipped}) | - | $0.0000 | - |`);
        continue;
      }
      const u = r.usageMetadata;
      const tok = u ? `${u.promptTokenCount ?? 0}/${u.thoughtsTokenCount ?? 0}/${u.totalTokenCount ?? 0}` : "-";
      const mode = [r.task, r.resolution, r.thinkingLevel, r.background].filter(Boolean).join(" · ") || "-";
      const metrics = [];
      if (r.dimensions) metrics.push(r.dimensions);
      if (r.unmaskedMad !== undefined) metrics.push(`unmasked MAD ${r.unmaskedMad.toFixed(2)}`);
      if (r.slicedBorderMad !== undefined) metrics.push(`sliced border MAD ${r.slicedBorderMad.toFixed(2)}`);
      if (r.internalCrossSeamMad !== undefined) metrics.push(`cross-seam MAD ${r.internalCrossSeamMad.toFixed(2)}`);
      if (r.vp8lKb !== undefined) metrics.push(`${r.vp8lChunk} ${r.vp8lKb} KB (${r.vp8lBytes} B)`);
      if (r.vectorOnly !== undefined) metrics.push(`vectorOnly=${r.vectorOnly} (${r.svgBytes} B)`);
      if (r.channels !== undefined) metrics.push(`channels=${r.channels}`);
      lines.push(`| \`${r.name}\` | ${mode} | ${tok} | $${(r.costUsd || 0).toFixed(4)} | ${metrics.join(", ") || "-"} |`);
    }
    lines.push("");
    const mdText = mask(lines.join("\n"));
    fs.writeFileSync(path.join(OUT_DIR, "report.md"), mdText);
    log(mdText);
  }
  if (runError) throw runError;
}

runSpike().catch((e) => {
  console.error(mask(e?.stack || e));
  process.exit(1);
});
