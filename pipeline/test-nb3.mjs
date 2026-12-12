// Free unit + PIPELINE_MOCK=1 E2E tests for Nano Banana 3 (gemini-nano-banana-3),
// macro 2x2 camera/slicing, hard binary masking, no_render, and checks scaling (#259).
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { cameraAtPx, cellCamera, cellId, FRAME_PX, MPP } from "./grid.mjs";
import { stitchBase, stitchHires } from "./stitch.mjs";
import { checkFrame } from "./checks.mjs";
import { overlapMad } from "./seams.mjs";
import {
  NB3_MODEL,
  NB3_PRICING,
  MACRO_BORDER_LOCK_PX,
  buildCheckerboardMask,
  buildGeminiRequest,
  compositeMask,
  estimateGeminiUsd,
  macro2x2Camera,
  macro2x2Cells,
  sliceMacro2x2,
} from "./gemini-nb3.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));

// 1. Pricing & token estimator
{
  assert.equal(NB3_MODEL, "gemini-nano-banana-3");
  assert.deepEqual(NB3_PRICING.imageTokens, { "1K": 1120, "2K": 1680, "4K": 3780, "8K": 11340 });

  // Standard 2K with prompt + thoughts
  const usd2k = estimateGeminiUsd(
    { promptTokenCount: 2240, candidatesTokenCount: 1680, thoughtsTokenCount: 400, totalTokenCount: 4320 },
    { resolution: "2K", batch: false, imageCount: 1 }
  );
  // (2240*1.5 + 400*7.5 + 1680*30) / 1e6 = (3360 + 3000 + 50400) / 1e6 = 0.05676
  assert.equal(usd2k, 0.05676);

  // Batch 50% discount
  const usd2kBatch = estimateGeminiUsd(
    { promptTokenCount: 2240, candidatesTokenCount: 1680, thoughtsTokenCount: 400, totalTokenCount: 4320 },
    { resolution: "2K", batch: true, imageCount: 1 }
  );
  assert.equal(usd2kBatch, 0.02838);

  // Included-thoughts style usageMetadata does not double count
  const usdIncluded = estimateGeminiUsd(
    { promptTokenCount: 1000, candidatesTokenCount: 1520, thoughtsTokenCount: 400, totalTokenCount: 2520 },
    { resolution: "1K", batch: false, imageCount: 1 }
  );
  // (1000*1.5 + 400*7.5 + 1120*30) / 1e6 = (1500 + 3000 + 33600) / 1e6 = 0.0381
  assert.equal(usdIncluded, 0.0381);

  // Nominal fallback without usageMetadata
  assert.equal(estimateGeminiUsd(null, { resolution: "4K", batch: false }), 0.1134);
  assert.equal(estimateGeminiUsd(null, { resolution: "4K", batch: true }), 0.0567);
  console.log("nb3 pricing: exact & batch discounts OK");
}

// 2. Request builder constraints & schema validation
{
  const dummyBuf = Buffer.from("abc");
  const req = buildGeminiRequest({
    text: "Redraw",
    inputs: [
      { mimeType: "image/png", buf: dummyBuf, referenceType: "BASE_IMAGE" },
      { mimeType: "image/png", buf: dummyBuf, referenceType: "MASK" },
    ],
    resolution: "2k",
    thinkingLevel: "medium",
    grounding: true,
    background: "transparent",
  });
  assert.equal(req.generationConfig.imageConfig.imageSize, "2K");
  assert.equal(req.generationConfig.imageConfig.aspectRatio, "1:1");
  assert.equal(req.generationConfig.imageConfig.background, "TRANSPARENT");
  assert.ok(!("imageOutputOptions" in req.generationConfig.imageConfig), "imageOutputOptions omitted for v1beta compatibility");
  assert.deepEqual(req.generationConfig.thinkingConfig, { thinkingLevel: "MEDIUM" });
  assert.deepEqual(req.tools, [{ googleSearch: { searchTypes: { webSearch: {}, imageSearch: {} } } }]);
  assert.deepEqual(req.contents[0].parts[0].imageMetadata, { referenceType: "BASE_IMAGE" });
  assert.deepEqual(req.contents[0].parts[1].imageMetadata, { referenceType: "MASK" });
  for (const bad of ["temperature", "topP", "topK", "seed", "maxOutputTokens", "responseMimeType"]) {
    assert.ok(!(bad in req.generationConfig), `forbidden field ${bad} omitted`);
  }

  // UPSCALE omits text part AND omits aspectRatio
  const up = buildGeminiRequest({
    text: "ignored prompt",
    inputs: [{ mimeType: "image/png", buf: dummyBuf, width: 1024, height: 1024 }],
    resolution: "4K",
    task: "UPSCALE",
  });
  assert.ok(!up.contents[0].parts.some((p) => "text" in p), "UPSCALE omits text");
  assert.ok(!("aspectRatio" in up.generationConfig.imageConfig), "UPSCALE omits aspectRatio");
  assert.equal(up.generationConfig.imageConfig.task, "UPSCALE");
  assert.equal(up.generationConfig.imageConfig.imageSize, "4K");

  // SVG_LAYERING
  const svgReq = buildGeminiRequest({
    text: "Vectorize",
    inputs: [{ mimeType: "image/png", buf: dummyBuf }],
    resolution: "1K",
    task: "SVG_LAYERING",
  });
  assert.equal(svgReq.generationConfig.imageConfig.task, "SVG_LAYERING");

  // Validation error cases
  assert.throws(() => buildGeminiRequest({ resolution: "0.5K", inputs: [{ buf: dummyBuf }] }), /0\.5K/);
  assert.throws(() => buildGeminiRequest({ resolution: "1K", task: "UPSCALE", inputs: [{ buf: dummyBuf }] }), /2K, 4K, or 8K/);
  assert.throws(
    () => buildGeminiRequest({ resolution: "8K", task: "UPSCALE", inputs: [{ buf: dummyBuf, width: 1024, height: 1024 }] }),
    /2048/
  );
  assert.throws(() => buildGeminiRequest({ resolution: "4K", task: "UPSCALE", grounding: true, inputs: [{ buf: dummyBuf }] }), /grounding/i);
  assert.throws(() => buildGeminiRequest({ resolution: "1K", task: "SVG_LAYERING", grounding: true, inputs: [{ buf: dummyBuf }] }), /grounding/i);
  assert.throws(() => buildGeminiRequest({ background: "TRANSPARENT", mimeType: "image/jpeg", inputs: [{ buf: dummyBuf }] }), /image\/png/);
  console.log("nb3 request builder: constraints & invariants OK");
}

// 3. compositeMask (0.00 MAD on #000000 regions) + buildCheckerboardMask
{
  const S = 128;
  const baseRaw = Buffer.alloc(S * S * 3);
  const editRaw = Buffer.alloc(S * S * 3);
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const p = (y * S + x) * 3;
    baseRaw[p] = (x * 2) % 256; baseRaw[p + 1] = (y * 2) % 256; baseRaw[p + 2] = 90;
    // Simulate SynthID drift across whole image + intentional change inside white mask
    editRaw[p] = Math.min(255, baseRaw[p] + 3);
    editRaw[p + 1] = Math.max(0, baseRaw[p + 1] - 2);
    editRaw[p + 2] = 220;
  }
  const [basePng, editPng, maskPng] = await Promise.all([
    sharp(baseRaw, { raw: { width: S, height: S, channels: 3 } }).png().toBuffer(),
    sharp(editRaw, { raw: { width: S, height: S, channels: 3 } }).png().toBuffer(),
    buildCheckerboardMask({ left: true, top: true, right: false, bottom: false }, S, 16),
  ]);
  const compPng = await compositeMask(basePng, editPng, maskPng);
  const compRaw = await sharp(compPng).removeAlpha().raw().toBuffer();
  const maskRaw = await sharp(maskPng).removeAlpha().greyscale().raw().toBuffer();
  let lockedDiff = 0, lockedN = 0, editedDiff = 0, editedN = 0;
  for (let i = 0, p = 0; i < S * S; i++, p += 3) {
    const d = Math.abs(compRaw[p] - baseRaw[p]) + Math.abs(compRaw[p + 1] - baseRaw[p + 1]) + Math.abs(compRaw[p + 2] - baseRaw[p + 2]);
    if (maskRaw[i] <= 127) { lockedDiff += d; lockedN++; }
    else { editedDiff += Math.abs(compRaw[p + 2] - 220); editedN++; }
  }
  assert.equal(lockedN, S * S - (S - 16) * (S - 16));
  assert.equal(lockedDiff, 0, "locked (#000000) region is byte-exact 0.00 MAD");
  assert.equal(editedDiff, 0, "editable (#FFFFFF) region keeps edited pixels");
  assert.ok(editedN > 0);
  console.log("nb3 compositeMask & checkerboard mask: 0.00 MAD lock verified");
}

// 4. macro2x2Camera + macro2x2Cells + sliceMacro2x2 overlap math
{
  const cam = macro2x2Camera(0, 0);
  const ref = cameraAtPx(0.5 * 896, 0.5 * 896, 2048 * MPP);
  assert.deepEqual(cam, ref);
  assert.equal(cam.frustumWidthM, 512);
  assert.deepEqual(cam.direction, cellCamera(0, 0).direction);

  const cells = macro2x2Cells(-1, 2);
  assert.deepEqual(cells.map((c) => [c.slot, c.id, c.left, c.top]), [
    ["tl", "x-2_y4", 64, 64],
    ["tr", "x-1_y4", 960, 64],
    ["bl", "x-2_y5", 64, 960],
    ["br", "x-1_y5", 960, 960],
  ]);

  // Continuous 2048x2048 world pattern slices with 0.00 MAD internal cross overlap
  const raw2048 = Buffer.alloc(2048 * 2048 * 3);
  for (let y = 0; y < 2048; y++) for (let x = 0; x < 2048; x++) {
    const p = (y * 2048 + x) * 3;
    raw2048[p] = (x * 3 + y) % 256;
    raw2048[p + 1] = (x + y * 5) % 256;
    raw2048[p + 2] = ((x >> 3) * 19 + (y >> 3) * 31) % 256;
  }
  const buf2048 = await sharp(raw2048, { raw: { width: 2048, height: 2048, channels: 3 } }).png().toBuffer();
  const slices = await sliceMacro2x2(buf2048);
  const [tlRaw, trRaw, blRaw, brRaw] = await Promise.all([
    sharp(slices.tl).removeAlpha().raw().toBuffer(),
    sharp(slices.tr).removeAlpha().raw().toBuffer(),
    sharp(slices.bl).removeAlpha().raw().toBuffer(),
    sharp(slices.br).removeAlpha().raw().toBuffer(),
  ]);
  assert.equal(MACRO_BORDER_LOCK_PX, 192);
  assert.equal(overlapMad(trRaw, [{ di: -1, dj: 0, px: tlRaw }]), 0);
  assert.equal(overlapMad(blRaw, [{ di: 0, dj: -1, px: tlRaw }]), 0);
  assert.equal(overlapMad(brRaw, [{ di: -1, dj: -1, px: tlRaw }, { di: -1, dj: 0, px: blRaw }, { di: 0, dj: -1, px: trRaw }]), 0);

  // Adjacent macro-block (1, 0): locked outer 192 px preserves the full 128 px seam overlap after sliceMacro2x2
  const nextBaseRaw = Buffer.alloc(2048 * 2048 * 3, 20);
  const editedAllRaw = Buffer.alloc(2048 * 2048 * 3);
  for (let p = 0; p < editedAllRaw.length; p += 3) {
    editedAllRaw[p] = 240; editedAllRaw[p + 1] = 15; editedAllRaw[p + 2] = 99;
  }
  const pasteRightOverlap = (nbRaw, yOff) => {
    for (let y = 0; y < FRAME_PX; y++) {
      for (let mx = 0; mx < MACRO_BORDER_LOCK_PX; mx++) {
        const dst = ((yOff + y) * 2048 + mx) * 3;
        const src = (y * FRAME_PX + (FRAME_PX - MACRO_BORDER_LOCK_PX + mx)) * 3;
        nextBaseRaw[dst] = nbRaw[src];
        nextBaseRaw[dst + 1] = nbRaw[src + 1];
        nextBaseRaw[dst + 2] = nbRaw[src + 2];
      }
    }
  };
  pasteRightOverlap(trRaw, 64);
  pasteRightOverlap(brRaw, 960);

  const [nextBasePng, editedAllPng, nextMaskPng] = await Promise.all([
    sharp(nextBaseRaw, { raw: { width: 2048, height: 2048, channels: 3 } }).png().toBuffer(),
    sharp(editedAllRaw, { raw: { width: 2048, height: 2048, channels: 3 } }).png().toBuffer(),
    buildCheckerboardMask({ left: true }, 2048),
  ]);
  const compNext = await compositeMask(nextBasePng, editedAllPng, nextMaskPng, { width: 2048, height: 2048 });
  const nextSlices = await sliceMacro2x2(compNext);
  const [nextTlRaw, nextBlRaw] = await Promise.all([
    sharp(nextSlices.tl).removeAlpha().raw().toBuffer(),
    sharp(nextSlices.bl).removeAlpha().raw().toBuffer(),
  ]);
  assert.equal(overlapMad(nextTlRaw, [{ di: -1, dj: 0, px: trRaw }], 1), 0, "sliced tl retains full 128 px locked overlap");
  assert.equal(overlapMad(nextBlRaw, [{ di: -1, dj: 0, px: brRaw }], 1), 0, "sliced bl retains full 128 px locked overlap");
  console.log("nb3 macro2x2 geometry, slice & 192 px border-lock survival: 0.00 MAD verified");
}

// 5. checks.mjs 2048 & 4096 shiftPx scaling
{
  const mkChecker = async (size, sx = 0, sy = 0) => {
    const buf = Buffer.alloc(size * size * 3);
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
      const X = x - sx, Y = y - sy;
      const v = ((Math.floor(X / (size / 8)) + Math.floor(Y / (size / 8))) & 1) ? 210 : 40;
      const p = (y * size + x) * 3;
      buf[p] = v; buf[p + 1] = v; buf[p + 2] = 120;
    }
    return sharp(buf, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer();
  };
  const b2k = await mkChecker(2048, 0, 0);
  const o2kOk = await mkChecker(2048, 8, 0); // 1 bin at S=256 => 8 px
  const o2kFail = await mkChecker(2048, 16, 0); // 2 bins => 16 px > 8
  assert.deepEqual((await checkFrame(b2k, o2kOk)).shiftPx, [8, 0]);
  assert.deepEqual((await checkFrame(b2k, o2kFail)).shiftPx, [16, 0]);
  assert.ok((await checkFrame(b2k, o2kFail)).reasons.includes("framing"));

  const b4k = await mkChecker(4096, 0, 0);
  const o4kFail = await mkChecker(4096, 16, 0); // 1 bin at S=256 => 16 px
  assert.deepEqual((await checkFrame(b4k, o4kFail)).shiftPx, [16, 0]);
  assert.ok((await checkFrame(b4k, o4kFail)).reasons.includes("framing"));
  console.log("checks.mjs: 2048 and 4096 shift scaling OK");
}

// 6. Validate all v2 prompt JSON schemas
{
  const prompts = [
    ["tile-gemini-v2-day-2x2", { model: "gemini-nano-banana-3", resolution: "2K", macro_2x2: true, thinking_level: "MEDIUM" }],
    ["tile-gemini-base-v1", { model: "gemini-nano-banana-3", resolution: "1K", neighbour_context: true, thinking_level: "MEDIUM" }],
    ["tile-gemini-v2-upscale-4k", { model: "gemini-nano-banana-3", resolution: "4K", task: "UPSCALE", no_render: true }],
    ["tile-gemini-v2-upscale-base-2k", { model: "gemini-nano-banana-3", resolution: "2K", task: "UPSCALE", no_render: true }],
    ["tile-gemini-v2-night-2x2", { model: "gemini-nano-banana-3", resolution: "2K", thinking_level: "MEDIUM", no_render: true }],
    ["tile-gemini-v2-mask-patch", { model: "gemini-nano-banana-3", resolution: "1K", thinking_level: "MINIMAL", no_render: true, mask_patch: true }],
  ];
  for (const [name, expected] of prompts) {
    const meta = JSON.parse(fs.readFileSync(path.join(here, "prompts", `${name}.json`), "utf8"));
    for (const [k, v] of Object.entries(expected)) assert.equal(meta[k], v, `${name}.${k}`);
    if (meta.prompt) assert.ok(fs.existsSync(path.join(here, "prompts", meta.prompt)), `${name} prompt txt exists`);
    else assert.equal(meta.task, "UPSCALE");
  }
  console.log("v2 prompts: all 5 schemas OK");
}

// 7. Full PIPELINE_MOCK=1 E2E: macro_2x2 + mask_border_lock + stitch + mask_patch + upscale-4k + night-2x2
{
  const WF_ENV_KEYS = [
    "MODE", "AREA", "BLOCKS", "RESUME_JOBS", "MAX_BLOCKS", "MAX_USD", "CHUNK_MAX_REQUESTS", "REBUILD",
    "CELLS", "PROMPT_VERSION", "RIVER_PROMPT_VERSION", "BATCH_SIZE", "MACRO_2X2", "REMASTER", "ATTEMPTS_PER_CELL",
  ];
  const cleanEnv = (extra = {}) => {
    const out = { ...process.env };
    for (const k of WF_ENV_KEYS) delete out[k];
    return { ...out, ...extra };
  };
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "itaverso-nb3-e2e-"));
  const tilesDir = path.join(tmp, "tiles-out");
  const workDir = path.join(tmp, "work");
  const baseEnv = cleanEnv({
    PIPELINE_MOCK: "1",
    TILES_DIR: tilesDir,
    WORK_DIR: workDir,
    ATTEMPTS_PER_CELL: "1",
    OPEN_SEA: "0",
  });
  try {
    // Pass 1: initial 2x2 macro block (0, 0) in centro -> 4 cells generated from 1 Gemini 2K call
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "e2e1", GITHUB_RUN_ATTEMPT: "1", AREA: "centro", BATCH_SIZE: "1", PROMPT_VERSION: "tile-gemini-v2-day-2x2", MACRO_2X2: "1" },
      stdio: "pipe",
    });
    const cov1 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "coverage.json"), "utf8"));
    assert.equal(cov1.totals.done, 4, "macro_2x2 batch=1 generates 4 cells");
    assert.equal(cov1.totals.gemini_calls, 1, "1 Gemini API call for 2x2 block");
    assert.equal(cov1.cells["x0_y0"].model, "gemini-nano-banana-3");
    assert.equal(cov1.cells["x1_y1"].prompt_version, "tile-gemini-v2-day-2x2");
    for (const id of ["x0_y0", "x1_y0", "x0_y1", "x1_y1"]) {
      assert.ok(fs.existsSync(path.join(tilesDir, "tiles", "centro", `${id}.webp`), `${id} frame written`));
    }

    // Check 0.00 MAD internal cross overlap across sliced 1024 frames BEFORE stitching!
    const f00 = await sharp(path.join(tilesDir, "tiles", "centro", "x0_y0.webp")).removeAlpha().raw().toBuffer();
    const f10 = await sharp(path.join(tilesDir, "tiles", "centro", "x1_y0.webp")).removeAlpha().raw().toBuffer();
    assert.ok(overlapMad(f10, [{ di: -1, dj: 0, px: f00 }], 1) < 2.0, "webp q90 internal cross near zero");

    // Pass 2: adjacent right 2x2 block (unmasked full 2x2 redraw)
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "e2e2", GITHUB_RUN_ATTEMPT: "1", AREA: "centro", CELLS: "x2_y0 x3_y0 x2_y1 x3_y1", PROMPT_VERSION: "tile-gemini-v2-day-2x2", MACRO_2X2: "1" },
      stdio: "pipe",
    });
    const cov2 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "coverage.json"), "utf8"));
    assert.equal(cov2.totals.done, 8);
    assert.equal(cov2.totals.gemini_calls, 2);
    const ledger2 = fs.readFileSync(path.join(tilesDir, "tiles", "ledger.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    const call2 = ledger2.find((r) => r.kind === "call" && r.call === 1 && r.run_id === "e2e2-1");
    assert.equal(call2.mask_border_lock, undefined, "unmasked macro_2x2 redraws full 2048 frame");

    // Stitch all 8 cells cleanly
    execFileSync("node", ["stitch.mjs"], { cwd: here, env: baseEnv, stdio: "pipe" });
    const stitchIdx = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "stitched", "index.json"), "utf8"));
    assert.equal(Object.keys(stitchIdx.cells).length, 8);

    // Pass 3: no_render surgical mask patch (does NOT consume manual reroll slot)
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "e2e3", GITHUB_RUN_ATTEMPT: "1", CELLS: "x0_y0", PROMPT_VERSION: "tile-gemini-v2-mask-patch" },
      stdio: "pipe",
    });
    const run3 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "runs", "e2e3-1.json"), "utf8"));
    assert.equal(run3.no_render, true);
    assert.equal(run3.google.requests, 0);
    assert.equal(run3.google.root_requests, 0);
    const cov3 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "coverage.json"), "utf8"));
    assert.equal(cov3.cells["x0_y0"].rerolls, 0, "mask_patch does not consume manual rerolls");
    assert.equal(cov3.cells["x0_y0"].prompt_version, "tile-gemini-v2-mask-patch");

    // Pass 4: no_render UPSCALE 4K writes 1792x1792 (0.125 m/px z9 target) without overwriting Day cell state
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "e2e4", GITHUB_RUN_ATTEMPT: "1", CELLS: "x0_y0", PROMPT_VERSION: "tile-gemini-v2-upscale-4k" },
      stdio: "pipe",
    });
    const up4kMeta = await sharp(path.join(tilesDir, "tiles", "stitched-2k", "centro", "x0_y0.webp")).metadata();
    assert.equal(up4kMeta.width, 1792);
    assert.equal(up4kMeta.height, 1792);
    const run4 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "runs", "e2e4-1.json"), "utf8"));
    assert.equal(run4.google.requests, 0);
    const cov4 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "coverage.json"), "utf8"));
    assert.equal(cov4.cells["x0_y0"].prompt_version, "tile-gemini-v2-mask-patch", "upscale-4k leaves canonical cell state intact");

    // Pass 5: no_render night-2x2 generates 4 sliced 1024x1024 tiles into night/
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "e2e5", GITHUB_RUN_ATTEMPT: "1", CELLS: "x0_y0 x1_y0 x0_y1 x1_y1", PROMPT_VERSION: "tile-gemini-v2-night-2x2" },
      stdio: "pipe",
    });
    const run5 = JSON.parse(fs.readFileSync(path.join(tilesDir, "tiles", "runs", "e2e5-1.json"), "utf8"));
    assert.equal(run5.google.requests, 0);
    assert.equal(run5.gemini.calls, 1);
    for (const id of ["x0_y0", "x1_y0", "x0_y1", "x1_y1"]) {
      const m = await sharp(path.join(tilesDir, "tiles", "night", "centro", `${id}.webp`)).metadata();
      assert.equal(m.width, 1024);
      assert.equal(m.height, 1024);
    }
    console.log("nb3 PIPELINE_MOCK=1 E2E (day-2x2, border-lock, stitch, mask-patch, upscale-4k, night-2x2): PASS");

    // 8. nb3-spike.mjs success & failed-run report persistence
    {
      const spikeOkWork = path.join(tmp, "spike-ok-work");
      const spikeOkOut = path.join(tmp, "spike-ok-out");
      execFileSync("node", ["nb3-spike.mjs"], {
        cwd: here,
        env: cleanEnv({
          PIPELINE_MOCK: "1",
          SPIKES: "upscale,mask,perception,assets",
          INCLUDE_RENDER: "1",
          TILES_DIR: tilesDir,
          WORK_DIR: spikeOkWork,
          OUT_DIR: spikeOkOut,
        }),
        stdio: "pipe",
      });
      const okJson = JSON.parse(fs.readFileSync(path.join(spikeOkOut, "report.json"), "utf8"));
      assert.equal(okJson.ok, true);
      assert.equal(okJson.totals.rawCleaned, true);
      assert.ok(!fs.existsSync(path.join(spikeOkWork, "raw")), "raw dir removed after mock spike");
      assert.ok(fs.existsSync(path.join(spikeOkOut, "report.md")), "mock spike writes report.md");
      const varB = okJson.results.find((r) => r.name === "macro2x2-centro-borderlock-b");
      assert.equal(varB?.slicedBorderMad, 0, "spike borderlock variant verifies sliced border MAD === 0");

      // Failure persistence test: HTTP 200 on call 1, HTTP 500 on call 2
      const baseDir = path.join(tilesDir, "tiles", "stitched", "base");
      fs.mkdirSync(baseDir, { recursive: true });
      fs.copyFileSync(path.join(tilesDir, "tiles", "stitched", "centro", "x0_y0.webp"), path.join(baseDir, "b0_0.webp"));

      const tinyPngB64 = (
        await sharp(Buffer.from([36, 147, 145]), { raw: { width: 1, height: 1, channels: 3 } }).png().toBuffer()
      ).toString("base64");
      let callCount = 0;
      const failSecret = "test-secret-key-xyz";
      const srv = http.createServer(async (req, res) => {
        callCount++;
        for await (const _ of req) { /* drain request body */ }
        if (callCount === 1) {
          res.writeHead(200, { "content-type": "application/json" });
          res.end(JSON.stringify({
            candidates: [{ finishReason: "STOP", content: { parts: [{ inlineData: { mimeType: "image/png", data: tinyPngB64 } }] } }],
            usageMetadata: { promptTokenCount: 1120, candidatesTokenCount: 3780, totalTokenCount: 4900 },
          }));
        } else {
          res.writeHead(500, { "content-type": "application/json" });
          res.end(JSON.stringify({ error: { code: 500, message: `simulated 500 error leaking ${failSecret}` } }));
        }
      });
      await new Promise((resolve) => srv.listen(0, "127.0.0.1", resolve));

      const spikeFailWork = path.join(tmp, "spike-fail-work");
      const spikeFailOut = path.join(tmp, "spike-fail-out");
      fs.mkdirSync(path.join(spikeFailWork, "raw"), { recursive: true });
      try {
        const port = srv.address().port;
        const exitCode = await new Promise((resolve, reject) => {
          const child = spawn("node", ["nb3-spike.mjs"], {
            cwd: here,
            env: cleanEnv({
              PIPELINE_MOCK: "0",
              INCLUDE_RENDER: "0",
              SPIKES: "upscale",
              GEMINI_API_KEY: failSecret,
              GEMINI_BASE_URL: `http://127.0.0.1:${port}`,
              TILES_DIR: tilesDir,
              WORK_DIR: spikeFailWork,
              OUT_DIR: spikeFailOut,
            }),
            stdio: "pipe",
          });
          child.on("error", reject);
          child.on("close", resolve);
        });
        assert.notEqual(exitCode, 0, "failing spike exits non-zero");

        const failJsonRaw = fs.readFileSync(path.join(spikeFailOut, "report.json"), "utf8");
        const failMd = fs.readFileSync(path.join(spikeFailOut, "report.md"), "utf8");
        const failJson = JSON.parse(failJsonRaw);

        assert.equal(failJson.ok, false);
        assert.equal(failJson.totals.calls, 2);
        assert.ok(failJson.totals.spentUsd > 0, "persisted report records partial USD spend");
        assert.equal(failJson.results.length, 1, "persisted report keeps completed result before failure");
        assert.equal(failJson.totals.rawCleaned, true);
        assert.ok(typeof failJson.error === "string" && failJson.error.includes("500"), "report.json captures failure status");
        assert.ok(!failJsonRaw.includes(failSecret), "report.json masks API key");

        assert.ok(failMd.includes("FAILED"), "report.md marks FAILED status");
        assert.ok(failMd.includes("upscale-detail-4k"), "report.md preserves completed result row");
        assert.ok(!failMd.includes(failSecret), "report.md masks API key");
        assert.ok(!fs.existsSync(path.join(spikeFailWork, "raw")), "raw dir removed on failure");
      } finally {
        await new Promise((resolve) => srv.close(resolve));
      }
      console.log("nb3-spike.mjs: success & failure report persistence OK");
    }

    // 7. Base z6 stitch upgrade (1792px, 1.0 m/px) & selective z9 hires index (#260)
    {
      const z6Root = path.join(tmp, "z6-stitch");
      const tilesDir = path.join(z6Root, "tiles");
      const outDir = path.join(tilesDir, "stitched");
      fs.mkdirSync(path.join(tilesDir, "base"), { recursive: true });
      const baseFrame = await sharp({
        create: { width: FRAME_PX, height: FRAME_PX, channels: 3, background: { r: 62, g: 122, b: 60 } },
      }).webp({ quality: 90 }).toBuffer();
      fs.writeFileSync(path.join(tilesDir, "base", "b0_0.webp"), baseFrame);
      fs.writeFileSync(path.join(tilesDir, "base", "b1_0.webp"), baseFrame);
      fs.writeFileSync(path.join(tilesDir, "base", "index.json"), JSON.stringify({
        cells: {
          b0_0: { file: "base/b0_0.webp", status: "done", model: "grok", prompt_version: "tile-base-v1" },
          b1_0: { file: "base/b1_0.webp", status: "done", model: "grok", prompt_version: "tile-base-v1" },
        },
      }));

      // Without stitched-2k/base, stitchBase stays at z5 (896px, 2.0 m/px)
      const z5Meta = await stitchBase(tilesDir, outDir);
      assert.equal(z5Meta.core_px, 896);
      assert.equal(z5Meta.metres_per_px, 2);

      // Partial stitched-2k/base (only 1 of 2 frames) stays at z5 so seams never diverge
      fs.mkdirSync(path.join(tilesDir, "stitched-2k", "base"), { recursive: true });
      const upscaledBase = await sharp({
        create: { width: 1792, height: 1792, channels: 3, background: { r: 64, g: 125, b: 62 } },
      }).webp({ quality: 90 }).toBuffer();
      fs.writeFileSync(path.join(tilesDir, "stitched-2k", "base", "b0_0.webp"), upscaledBase);

      const partialMeta = await stitchBase(tilesDir, outDir, () => {}, { force: true });
      assert.equal(partialMeta.core_px, 896);
      assert.equal(partialMeta.metres_per_px, 2);

      // Once all rendered base frames have stitched-2k/base, stitchBase upgrades to z6 (1792px, 1.0 m/px)
      fs.writeFileSync(path.join(tilesDir, "stitched-2k", "base", "b1_0.webp"), upscaledBase);
      const z6Meta = await stitchBase(tilesDir, outDir, () => {}, { force: true });
      assert.equal(z6Meta.core_px, 1792);
      assert.equal(z6Meta.metres_per_px, 1);
      const outImg = await sharp(path.join(outDir, "base", "b0_0.webp")).metadata();
      assert.equal(outImg.width, 1792);
      assert.equal(outImg.height, 1792);

      // Detail z9 hires index: creation, idempotency, and stale index cleanup when empty
      fs.mkdirSync(path.join(tilesDir, "stitched-2k", "centro"), { recursive: true });
      fs.writeFileSync(path.join(tilesDir, "stitched-2k", "centro", "x0_y0.webp"), upscaledBase);
      const hiresMeta = await stitchHires(tilesDir, [{ id: "x0_y0", i: 0, j: 0, area: "centro" }]);
      assert.equal(hiresMeta.core_px, 1792);
      assert.equal(hiresMeta.metres_per_px, 0.125);
      assert.equal(hiresMeta.cells.x0_y0.file, "centro/x0_y0.webp");
      const hiresAgain = await stitchHires(tilesDir, [{ id: "x0_y0", i: 0, j: 0, area: "centro" }]);
      assert.equal(hiresAgain.updated, hiresMeta.updated, "stitchHires preserves updated timestamp when unchanged");

      // Partial pull without "hires" preserves existing stitched-2k/index.json even when local files are absent
      fs.rmSync(path.join(tilesDir, "stitched-2k", "centro", "x0_y0.webp"));
      fs.writeFileSync(path.join(tilesDir, "objects.json"), JSON.stringify({
        objects: { "stitched-2k/centro/x0_y0.webp": { size: 1, sha256: "abc" } },
      }));
      fs.writeFileSync(path.join(z6Root, ".sourcesync.json"), JSON.stringify({ sets: ["frames", "stitched"] }));
      const skippedHires = await stitchHires(tilesDir, [{ id: "x0_y0", i: 0, j: 0, area: "centro" }]);
      assert.equal(skippedHires.updated, hiresMeta.updated);
      assert.ok(fs.existsSync(path.join(tilesDir, "stitched-2k", "index.json")), "unpulled hires preserves index.json");

      // Authoritative pull with "hires" cleans stale index.json once local hires files are gone
      fs.writeFileSync(path.join(z6Root, ".sourcesync.json"), JSON.stringify({ sets: ["frames", "stitched", "hires"] }));
      const hiresCleared = await stitchHires(tilesDir, [{ id: "x0_y0", i: 0, j: 0, area: "centro" }]);
      assert.equal(hiresCleared, null);
      assert.ok(!fs.existsSync(path.join(tilesDir, "stitched-2k", "index.json")), "empty hires cleans stale index.json");
      console.log("z6 base stitch & z9 hires index (#260) OK");
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}
