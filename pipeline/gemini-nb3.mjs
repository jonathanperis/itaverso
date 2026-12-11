// Nano Banana 3 (gemini-nano-banana-3) request builder, token/USD cost estimator,
// lossless mask compositor, and 2x2 macro-tile camera/slice geometry (#259, ADR-003).
import sharp from "sharp";
import { CELL_PX, FRAME_PX, MPP, cameraAtPx, cellId } from "./grid.mjs";

export const NB3_MODEL = "gemini-nano-banana-3";
export const MACRO_BORDER_LOCK_PX = 64 + (FRAME_PX - CELL_PX); // 192 = 64 px crop margin + 128 px cell seam overlap

export const NB3_PRICING = {
  inputPerM: 1.5,
  thinkingPerM: 7.5,
  imagePerM: 30.0,
  imageTokens: { "1K": 1120, "2K": 1680, "4K": 3780, "8K": 11340 },
};

const VALID_RESOLUTIONS = new Set(["1K", "2K", "4K", "8K"]);
const VALID_UPSCALE_RESOLUTIONS = new Set(["2K", "4K", "8K"]);
const VALID_BACKGROUNDS = new Set(["TRANSPARENT", "OPAQUE", "AUTO"]);
const VALID_THINKING_LEVELS = new Set(["MINIMAL", "MEDIUM", "HIGH"]);
const VALID_TASKS = new Set(["UPSCALE", "SVG_LAYERING"]);

/**
 * Exact USD cost from Gemini `usageMetadata` token counts (50% off when `batch = true`).
 * Falls back to nominal image token pricing when `usageMetadata` is absent.
 */
export function estimateGeminiUsd(usageMetadata, { resolution = "1K", batch = false, imageCount = 1 } = {}) {
  const res = String(resolution || "1K").toUpperCase();
  const perImg = NB3_PRICING.imageTokens[res] ?? NB3_PRICING.imageTokens["1K"];
  const discount = batch ? 0.5 : 1.0;
  const imgTokens = Math.max(0, Number(imageCount) || 0) * perImg;

  if (!usageMetadata || typeof usageMetadata !== "object") {
    return +((imgTokens / 1e6) * NB3_PRICING.imagePerM * discount).toFixed(6);
  }

  const promptTokens = Math.max(0, Number(usageMetadata.promptTokenCount ?? usageMetadata.prompt_tokens ?? 0) || 0);
  const candTokens = Math.max(0, Number(usageMetadata.candidatesTokenCount ?? 0) || 0);
  const thoughtsTokens = Math.max(0, Number(usageMetadata.thoughtsTokenCount ?? 0) || 0);
  const totalTokens = usageMetadata.totalTokenCount != null ? Number(usageMetadata.totalTokenCount) : null;

  // In Gemini v1beta, candidatesTokenCount usually excludes thoughtsTokenCount; handle the
  // alternative case where totalTokenCount == prompt + candidates cleanly without double-counting.
  const thoughtsIncludedInCand = totalTokens !== null && Math.abs(totalTokens - (promptTokens + candTokens)) <= 1 && thoughtsTokens > 0;
  const nonImageTextAndThoughts = thoughtsIncludedInCand
    ? Math.max(thoughtsTokens, candTokens - imgTokens)
    : thoughtsTokens + Math.max(0, candTokens - imgTokens);

  const usd =
    (promptTokens * NB3_PRICING.inputPerM +
      nonImageTextAndThoughts * NB3_PRICING.thinkingPerM +
      imgTokens * NB3_PRICING.imagePerM) /
    1e6;

  return +(usd * discount).toFixed(6);
}

/**
 * Build a validated Gemini `generateContent` request body for `gemini-nano-banana-3`
 * (or legacy `gemini-nano-banana-2.1` prompts). Never emits unsupported sampling fields.
 */
export function buildGeminiRequest({
  model = NB3_MODEL,
  text = null,
  inputs = [],
  resolution = "1K",
  task = null,
  background = null,
  mimeType = null,
  thinkingLevel = null,
  grounding = false,
  aspectRatio = "1:1",
} = {}) {
  if (!model || typeof model !== "string") throw new Error("Gemini model must be a non-empty string");

  const res = String(resolution || "1K").toUpperCase();
  if (!VALID_RESOLUTIONS.has(res)) {
    throw new Error(`Invalid Gemini imageSize '${resolution}': expected 1K, 2K, 4K, or 8K`);
  }

  const taskUpper = task ? String(task).toUpperCase() : null;
  if (taskUpper && !VALID_TASKS.has(taskUpper)) {
    throw new Error(`Unsupported Gemini imageConfig.task '${task}'`);
  }

  if (taskUpper === "UPSCALE") {
    if (!VALID_UPSCALE_RESOLUTIONS.has(res)) {
      throw new Error(`UPSCALE requires 2K, 4K, or 8K imageSize (got '${res}')`);
    }
    if (grounding === true) {
      throw new Error("Search grounding cannot be combined with task=UPSCALE");
    }
    if (res === "8K" && inputs.length > 0) {
      const first = inputs[0];
      const w = first?.width ?? first?.meta?.width;
      const h = first?.height ?? first?.meta?.height;
      const dims = [w, h].filter((v) => Number.isFinite(v));
      if (dims.length && Math.max(...dims) < 2048) {
        throw new Error(`8K UPSCALE requires >= 2048 px input dimension (got ${dims.join("x")})`);
      }
    }
  }

  if (taskUpper === "SVG_LAYERING" && grounding === true) {
    throw new Error("Search grounding cannot be combined with task=SVG_LAYERING");
  }

  const parts = [];
  for (const im of inputs || []) {
    let data = im?.base64 || null;
    if (!data && Buffer.isBuffer(im?.buf)) data = im.buf.toString("base64");
    else if (!data && im?.dataUrl) {
      const idx = String(im.dataUrl).indexOf(",");
      data = idx >= 0 ? String(im.dataUrl).slice(idx + 1) : String(im.dataUrl);
    }
    if (!data) throw new Error("Gemini input image is missing pixel payload (buf, base64, or dataUrl)");
    const part = {
      inline_data: {
        mime_type: im.mimeType || im.mime_type || "image/png",
        data,
      },
    };
    const refType = im.referenceType || im.imageMetadata?.referenceType;
    if (refType) {
      part.imageMetadata = { referenceType: String(refType).toUpperCase() };
    }
    parts.push(part);
  }

  if (text && taskUpper !== "UPSCALE") {
    parts.push({ text });
  }

  const imageConfig = { imageSize: res };
  if (taskUpper) {
    imageConfig.task = taskUpper;
  }
  if (taskUpper !== "UPSCALE" && aspectRatio) {
    imageConfig.aspectRatio = aspectRatio;
  }

  if (background !== null && background !== undefined && background !== "") {
    const bgUpper = String(background).toUpperCase();
    if (!VALID_BACKGROUNDS.has(bgUpper)) {
      throw new Error(`Invalid Gemini imageConfig.background '${background}': expected TRANSPARENT, OPAQUE, or AUTO`);
    }
    imageConfig.background = bgUpper;
    if (bgUpper === "TRANSPARENT") {
      if (mimeType && String(mimeType).toLowerCase() !== "image/png") {
        throw new Error(`background=TRANSPARENT requires image/png output (got '${mimeType}')`);
      }
      imageConfig.imageOutputOptions = { mimeType: "image/png" };
    } else if (mimeType) {
      imageConfig.imageOutputOptions = { mimeType };
    }
  } else if (mimeType) {
    imageConfig.imageOutputOptions = { mimeType };
  }

  const generationConfig = {
    responseModalities: taskUpper === "UPSCALE" ? ["IMAGE"] : ["TEXT", "IMAGE"],
    imageConfig,
  };

  if (thinkingLevel !== null && thinkingLevel !== undefined && thinkingLevel !== "") {
    const levelUpper = String(thinkingLevel).toUpperCase();
    if (!VALID_THINKING_LEVELS.has(levelUpper)) {
      throw new Error(`Invalid thinkingLevel '${thinkingLevel}': expected MINIMAL, MEDIUM, or HIGH`);
    }
    generationConfig.thinkingConfig = { thinkingLevel: levelUpper };
  }

  const body = {
    contents: [{ parts }],
    generationConfig,
  };

  if (grounding === true) {
    body.tools = [{ googleSearch: { searchTypes: { webSearch: {}, imageSearch: {} } } }];
  }

  return body;
}

/**
 * Lossless binary mask composite: forces exact `baseBuf` RGB pixels wherever `maskBuf <= 127`
 * (0.00 MAD lock eliminating SynthID / compression drift on preserved regions).
 */
export async function compositeMask(baseBuf, editedBuf, maskBuf, { width, height } = {}) {
  const baseMeta = await sharp(baseBuf).metadata();
  const w = width || baseMeta.width;
  const h = height || baseMeta.height;
  if (!w || !h) throw new Error("compositeMask could not determine target width/height");

  const [base, edited, mask] = await Promise.all([
    sharp(baseBuf).removeAlpha().resize(w, h, { fit: "fill" }).raw().toBuffer(),
    sharp(editedBuf).removeAlpha().resize(w, h, { fit: "fill" }).raw().toBuffer(),
    sharp(maskBuf).removeAlpha().resize(w, h, { fit: "fill", kernel: "nearest" }).greyscale().raw().toBuffer(),
  ]);

  const out = Buffer.allocUnsafe(w * h * 3);
  for (let i = 0, p = 0; i < mask.length; i++, p += 3) {
    const src = mask[i] <= 127 ? base : edited;
    out[p] = src[p];
    out[p + 1] = src[p + 1];
    out[p + 2] = src[p + 2];
  }

  return sharp(out, { raw: { width: w, height: h, channels: 3 } }).png().toBuffer();
}

/**
 * Build a hard binary RGB PNG mask (`#000000` locked on outer `borderPx` strips of drawn sides
 * `{ left, right, top, bottom }`, `#FFFFFF` editable elsewhere). Defaults to `MACRO_BORDER_LOCK_PX`
 * (192 px) for 2048x2048 macro blocks so the full 128 px seam overlap survives `sliceMacro2x2`.
 */
export async function buildCheckerboardMask(drawnSides = {}, size = 2048, borderPx = MACRO_BORDER_LOCK_PX) {
  const { left = false, right = false, top = false, bottom = false } = drawnSides || {};
  const b = Math.max(0, Math.min(size, Math.floor(borderPx)));
  const raw = Buffer.alloc(size * size * 3, 255);

  for (let y = 0; y < size; y++) {
    const rowLocked = (top && y < b) || (bottom && y >= size - b);
    for (let x = 0; x < size; x++) {
      if (rowLocked || (left && x < b) || (right && x >= size - b)) {
        const p = (y * size + x) * 3;
        raw[p] = 0;
        raw[p + 1] = 0;
        raw[p + 2] = 0;
      }
    }
  }

  return sharp(raw, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer();
}

/**
 * Orthographic grid camera centered on the 2x2 macro-block (bi, bj) covering
 * cells i in [2*bi, 2*bi+1], j in [2*bj, 2*bj+1] at 2048 px (512 m frustum).
 */
export function macro2x2Camera(bi, bj) {
  const cx = (2 * bi + 0.5) * CELL_PX;
  const cy = (2 * bj + 0.5) * CELL_PX;
  return cameraAtPx(cx, cy, 2048 * MPP);
}

/**
 * Constituent 4 detail cells and their exact 1024x1024 frame extraction coordinates
 * inside a 2048x2048 macro-block render (128 px shared internal overlap, 64 px outer margin).
 */
export function macro2x2Cells(bi, bj) {
  const i0 = 2 * bi;
  const j0 = 2 * bj;
  return [
    { slot: "tl", i: i0, j: j0, id: cellId(i0, j0), left: 64, top: 64, width: FRAME_PX, height: FRAME_PX },
    { slot: "tr", i: i0 + 1, j: j0, id: cellId(i0 + 1, j0), left: 960, top: 64, width: FRAME_PX, height: FRAME_PX },
    { slot: "bl", i: i0, j: j0 + 1, id: cellId(i0, j0 + 1), left: 64, top: 960, width: FRAME_PX, height: FRAME_PX },
    { slot: "br", i: i0 + 1, j: j0 + 1, id: cellId(i0 + 1, j0 + 1), left: 960, top: 960, width: FRAME_PX, height: FRAME_PX },
  ];
}

/**
 * Slice a 2048x2048 macro-block PNG/image into its 4 constituent 1024x1024 cell frames.
 */
export async function sliceMacro2x2(buf2048) {
  const meta = await sharp(buf2048).metadata();
  const src =
    meta.width === 2048 && meta.height === 2048
      ? buf2048
      : await sharp(buf2048).resize(2048, 2048, { fit: "fill" }).png().toBuffer();

  const crops = [
    ["tl", 64, 64],
    ["tr", 960, 64],
    ["bl", 64, 960],
    ["br", 960, 960],
  ];

  const entries = await Promise.all(
    crops.map(async ([slot, left, top]) => [
      slot,
      await sharp(src).extract({ left, top, width: FRAME_PX, height: FRAME_PX }).png().toBuffer(),
    ])
  );

  return Object.fromEntries(entries);
}
