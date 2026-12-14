// Free unit + PIPELINE_MOCK=1 E2E tests for populated REMASTER (#261) and batch-jobs.mjs (#261, #262).
import assert from "node:assert/strict";
import { execFile, execFileSync } from "node:child_process";
import { promisify } from "node:util";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX } from "./grid.mjs";
import { loadCells, areaKeys } from "./order.mjs";
import { SEA_IDS } from "./sea.mjs";
import {
  packAuxCellVp8l,
  extractNightLightmap,
  sanitizeFgCell,
  buildMacroBlockList,
} from "./batch-jobs.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));

// 1. areaKeys("populated") and buildMacroBlockList exact counts (#261)
{
  const cellsDef = loadCells();
  assert.deepEqual(areaKeys(cellsDef, "populated"), ["centro", "sonhos-boca", "inner-ring", "south-strip"]);
  const popBlocks = buildMacroBlockList(cellsDef, "populated");
  assert.equal(popBlocks.length, 196, "populated covers 196 unique 2x2 macro blocks");

  const fgBlocks = JSON.parse(fs.readFileSync(path.join(here, "fg-blocks.json"), "utf8")).blocks;
  assert.equal(fgBlocks.length, 44, "fg-blocks.json defines 44 hero blocks");
  assert.ok(!fgBlocks.includes("m-1_1"), "sea-dominated m-1_1 excluded from fg-blocks.json");
  const popById = new Map(popBlocks.map((b) => [b.id, b]));
  for (const b of popBlocks) {
    for (const c of b.cells) assert.ok(areaKeys(cellsDef, "populated").includes(c.area), `block ${b.id} does not pull out-of-area cell ${c.id} (${c.area})`);
  }
  for (const id of fgBlocks) {
    const blk = popById.get(id);
    assert.ok(blk, `hero block ${id} is in populated grid`);
    const nonSeaCount = blk.slots.filter((s) => s.cell && !SEA_IDS.has(s.cell.id)).length;
    assert.ok(nonSeaCount >= 2, `hero block ${id} has >= 2 non-sea cells (got ${nonSeaCount})`);
  }
  console.log("populated area & 44 fg hero blocks: exact counts OK");
}

// 2. packAuxCellVp8l produces 256x256 A=255 VP8L with 7-bit ground-calibrated normals + semantic/puddle/glass bits (#262)
{
  const norm = Buffer.alloc(CELL_PX * CELL_PX * 3);
  const seg = Buffer.alloc(CELL_PX * CELL_PX * 3);
  for (let y = 0; y < CELL_PX; y++) for (let x = 0; x < CELL_PX; x++) {
    const k = (y * CELL_PX + x) * 3;
    const isRoof = x >= 200 && x < 500 && y >= 200 && y < 400;
    const isGlass = isRoof && x >= 320 && x < 360;
    // Slight ground normal drift (+10, -8) around flat (128,128) to test N_flat calibration
    norm[k] = isRoof ? 200 : 138;
    norm[k + 1] = isRoof ? 92 : 120;
    norm[k + 2] = 250;

    if (isGlass) {
      seg[k] = 35; seg[k + 1] = 220; seg[k + 2] = 240; // class 6 glass
    } else if (isRoof) {
      seg[k] = 210; seg[k + 1] = 82; seg[k + 2] = 32; // class 4 terracotta
    } else {
      seg[k] = 24; seg[k + 1] = 24; seg[k + 2] = y > 600 ? 180 : 24; // class 0 ground (+puddle stripe)
    }
  }
  const packed = await packAuxCellVp8l(norm, seg, { size: 256 });
  assert.equal(packed.size, 256);
  assert.equal(packed.webp.subarray(12, 16).toString("ascii"), "VP8L");

  const { data, info } = await sharp(packed.webp).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  assert.equal(info.width, 256);
  assert.equal(info.channels, 4);
  for (let p = 0; p < 256 * 256; p++) {
    assert.equal(data[p * 4 + 3], 255, "aux alpha forced strictly opaque 255");
    assert.equal(data[p * 4] & 1, 0, "R bit 0 masked for 7-bit Nx");
    assert.equal(data[p * 4 + 1] & 1, 0, "G bit 0 masked for 7-bit Ny");
  }
  // Ground pixel (10, 10) calibrated back to ~128, 128, class 0
  const gp = (10 * 256 + 10) * 4;
  assert.ok(Math.abs(data[gp] - 128) <= 2, `calibrated ground Nx ${data[gp]}`);
  assert.ok(Math.abs(data[gp + 1] - 128) <= 2, `calibrated ground Ny ${data[gp + 1]}`);
  assert.equal(data[gp + 2] >> 5, 0, "ground class = 0");
  // Glass pixel inside roof (x~340/896*256=97, y~300/896*256=86)
  const gl = (86 * 256 + 97) * 4;
  assert.equal(data[gl + 2] >> 5, 6, "glass class = 6");
  assert.equal(data[gl + 2] & 1, 1, "window_glass bit set");
  console.log("packAuxCellVp8l (A=255 VP8L + N_flat calibration + semantic bits): OK");
}

// 3. extractNightLightmap enforces shadow-safe <= 2/255 residual on dark shadows/ink/forest (#262)
{
  const day = Buffer.alloc(CELL_PX * CELL_PX * 3);
  const night = Buffer.alloc(CELL_PX * CELL_PX * 3);
  const seg = Buffer.alloc(CELL_PX * CELL_PX * 3);
  for (let y = 0; y < CELL_PX; y++) for (let x = 0; x < CELL_PX; x++) {
    const k = (y * CELL_PX + x) * 3;
    const isForest = x < 200;
    const isInk = x >= 220 && x < 240 && y >= 220 && y < 240;
    const isLamp = Math.hypot(x - 500, y - 500) < 40;
    if (isForest) {
      day[k] = 50; day[k + 1] = 95; day[k + 2] = 48;
      night[k] = 200; night[k + 1] = 160; night[k + 2] = 60; // even spurious warm glow on forest zeroed
      seg[k] = 44; seg[k + 1] = 155; seg[k + 2] = 52;
    } else if (isInk) {
      day[k] = 58; day[k + 1] = 42; day[k + 2] = 32; // #3a2a20 ink
      night[k] = 140; night[k + 1] = 100; night[k + 2] = 40;
      seg[k] = 24; seg[k + 1] = 24; seg[k + 2] = 24;
    } else if (isLamp) {
      day[k] = 180; day[k + 1] = 175; day[k + 2] = 165;
      night[k] = 252; night[k + 1] = 188; night[k + 2] = 74; // real warm streetlamp
      seg[k] = 24; seg[k + 1] = 24; seg[k + 2] = 24;
    } else {
      // Dark indigo moonlit shadow
      day[k] = 150; day[k + 1] = 145; day[k + 2] = 135;
      night[k] = 24; night[k + 1] = 32; night[k + 2] = 52;
      seg[k] = 24; seg[k + 1] = 24; seg[k + 2] = 24;
    }
  }
  const aux = await packAuxCellVp8l(Buffer.alloc(CELL_PX * CELL_PX * 3, 128), seg, { size: 256 });
  const auxRaw = await sharp(aux.webp).ensureAlpha().raw().toBuffer();
  const lm = await extractNightLightmap(day, night, { auxRgba256: auxRaw, size: 256 });
  const lmRaw = await sharp(lm.webp).ensureAlpha().raw().toBuffer();
  // Forest pixel (10, 100) and shadow pixel (180, 100) <= 2/255
  const fp = (100 * 256 + 10) * 4;
  const sp = (100 * 256 + 180) * 4;
  assert.ok(lmRaw[fp] <= 2 && lmRaw[fp + 1] <= 2 && lmRaw[fp + 2] <= 2, `forest residual <= 2: ${lmRaw[fp]},${lmRaw[fp + 1]}`);
  assert.ok(lmRaw[sp] <= 2 && lmRaw[sp + 1] <= 2 && lmRaw[sp + 2] <= 2, `shadow residual <= 2: ${lmRaw[sp]},${lmRaw[sp + 1]}`);
  assert.equal(lmRaw[sp + 3], 255);
  // Warm streetlamp center (~500/896*256 = 143, 143) shines brightly
  const lp = (143 * 256 + 143) * 4;
  assert.ok(lmRaw[lp] > 100 && lmRaw[lp + 1] > 70, `warm lamp preserved: ${lmRaw[lp]},${lmRaw[lp + 1]},${lmRaw[lp + 2]}`);
  console.log("extractNightLightmap (shadow/forest/ink suppression <= 2/255): OK");
}

// 3b. sanitizeFgCell preserves shifted genuine cutouts and wipes hallucinated sea buildings (#280)
{
  const S = CELL_PX;
  // Genuine cutout matching stitched roof (shifted by 2 px)
  const stitched = Buffer.alloc(S * S * 3);
  const fgOk = Buffer.alloc(S * S * 4);
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const k = (y * S + x) * 3;
    const isRoof = x >= 200 && x < 500 && y >= 200 && y < 500;
    stitched[k] = isRoof ? 200 : 28;
    stitched[k + 1] = isRoof ? 105 : 140;
    stitched[k + 2] = isRoof ? 61 : 162;
    if (x >= 202 && x < 502 && y >= 202 && y < 502) {
      const q = (y * S + x) * 4;
      fgOk[q] = 200; fgOk[q + 1] = 105; fgOk[q + 2] = 61; fgOk[q + 3] = 255;
    }
  }
  const resOk = sanitizeFgCell(fgOk, stitched);
  assert.equal(resOk.rejectedCell, false);
  assert.equal(resOk.wipedBlocks, 0);
  assert.equal(resOk.opaque, 300 * 300);

  // Full-cell hallucinated church/roofs over ocean
  const seaRgb = Buffer.alloc(S * S * 3);
  const fgFake = Buffer.alloc(S * S * 4);
  const auxWater = Buffer.alloc(256 * 256 * 4);
  for (let p = 0; p < 256 * 256; p++) {
    auxWater[p * 4] = 128; auxWater[p * 4 + 1] = 128; auxWater[p * 4 + 2] = 1 << 5; auxWater[p * 4 + 3] = 255;
  }
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const k = (y * S + x) * 3;
    seaRgb[k] = 26; seaRgb[k + 1] = 142; seaRgb[k + 2] = 166;
    if (x >= 100 && x < 500 && y >= 200 && y < 600) {
      const q = (y * S + x) * 4;
      fgFake[q] = 215; fgFake[q + 1] = 185; fgFake[q + 2] = 145; fgFake[q + 3] = 255;
    }
  }
  const resFake = sanitizeFgCell(fgFake, seaRgb, { auxRgba: auxWater });
  assert.equal(resFake.rejectedCell, true);
  assert.equal(resFake.opaque, 0);

  // Partial-cell hallucination: 75% genuine roof + 25% hallucinated building over water
  const fgMixed = Buffer.alloc(S * S * 4);
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const q = (y * S + x) * 4;
    if (x >= 200 && x < 500 && y >= 200 && y < 440) {
      fgMixed[q] = 200; fgMixed[q + 1] = 105; fgMixed[q + 2] = 61; fgMixed[q + 3] = 255; // genuine (72k px)
    } else if (x >= 608 && x < 736 && y >= 608 && y < 736) {
      fgMixed[q] = 235; fgMixed[q + 1] = 215; fgMixed[q + 2] = 190; fgMixed[q + 3] = 255; // hallucinated 128x128 (16.4k px < 35%)
    }
  }
  const resMixed = sanitizeFgCell(fgMixed, stitched);
  assert.equal(resMixed.rejectedCell, false);
  assert.ok(resMixed.wipedBlocks > 0, "wiped hallucinated 32x32 blocks");
  assert.equal(resMixed.opaque, 300 * 240, "genuine roof cutout preserved");
  assert.equal(resMixed.rgba[(640 * S + 640) * 4 + 3], 0, "hallucinated patch cleared");
  console.log("sanitizeFgCell (shifted genuine preserved, full/partial hallucinations wiped): OK");
}

// 4. End-to-end PIPELINE_MOCK=1: REMASTER=1 populated upgrade + batch-jobs (upscale-z9, aux, night, fg)
{
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "itaverso-batch-jobs-e2e-"));
  const tilesDir = path.join(tmp, "tiles-out");
  const workDir = path.join(tmp, "work");
  const T = path.join(tilesDir, "tiles");
  fs.mkdirSync(T, { recursive: true });

  try {
    // Seed coverage.json with old Grok tile-v1 status: "done" on x0_y0..x1_y1 to verify REMASTER=1 upgrades them
    const oldCov = {
      cells: {
        x0_y0: { i: 0, j: 0, area: "centro", status: "done", file: "centro/x0_y0.webp", prompt_version: "tile-v1", model: "grok" },
        x1_y0: { i: 1, j: 0, area: "centro", status: "done", file: "centro/x1_y0.webp", prompt_version: "tile-v1", model: "grok" },
        x0_y1: { i: 0, j: 1, area: "centro", status: "done", file: "centro/x0_y1.webp", prompt_version: "tile-v1", model: "grok" },
        x1_y1: { i: 1, j: 1, area: "centro", status: "done", file: "centro/x1_y1.webp", prompt_version: "tile-v1", model: "grok" },
        "x2_y0": { i: 2, j: 0, area: "centro", status: "flagged", file: "centro/x2_y0.webp", prompt_version: "tile-v1", model: "grok" },
      },
    };
    fs.writeFileSync(path.join(T, "coverage.json"), JSON.stringify(oldCov));
    const dummyFrame = await sharp({
      create: { width: 1024, height: 1024, channels: 3, background: { r: 190, g: 120, b: 85 } },
    }).webp({ quality: 90 }).toBuffer();
    fs.mkdirSync(path.join(T, "centro"), { recursive: true });
    for (const id of ["x0_y0", "x1_y0", "x0_y1", "x1_y1", "x2_y0"]) {
      fs.writeFileSync(path.join(T, "centro", `${id}.webp`), dummyFrame);
    }

    const WF_ENV_KEYS = [
      "MODE", "AREA", "BLOCKS", "RESUME_JOBS", "MAX_BLOCKS", "MAX_USD", "CHUNK_MAX_REQUESTS", "REBUILD",
      "CELLS", "PROMPT_VERSION", "RIVER_PROMPT_VERSION", "BATCH_SIZE", "MACRO_2X2", "REMASTER", "ATTEMPTS_PER_CELL",
    ];
    const cleanEnv = { ...process.env };
    for (const k of WF_ENV_KEYS) delete cleanEnv[k];
    const baseEnv = {
      ...cleanEnv,
      PIPELINE_MOCK: "1",
      TILES_DIR: tilesDir,
      WORK_DIR: workDir,
      OPEN_SEA: "0",
    };

    // Without REMASTER=1, 0 eligible cells exist; with REMASTER=1, m0_0 upgrades cleanly without archiving history
    // and without selecting flagged x2_y0 or consuming manual reroll slots on explicit CELLS.
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "rem1", AREA: "populated", BATCH_SIZE: "2", ATTEMPTS_PER_CELL: "1", PROMPT_VERSION: "tile-gemini-v2-day-2x2", MACRO_2X2: "1", REMASTER: "1" },
      stdio: "pipe",
    });
    const covRem = JSON.parse(fs.readFileSync(path.join(T, "coverage.json"), "utf8"));
    assert.equal(covRem.cells.x0_y0.prompt_version, "tile-gemini-v2-day-2x2");
    assert.equal(covRem.cells.x1_y1.status, "done");
    assert.equal(covRem.cells.x2_y0.prompt_version, "tile-v1", "flagged cell is not overwritten by REMASTER=1");
    assert.ok(!fs.existsSync(path.join(T, "centro", "history")), "REMASTER=1 avoids bloating history/");

    // Explicit CELLS + REMASTER=1 runs startReroll path and must not write kind="reroll" to ledger.jsonl
    execFileSync("node", ["generate.mjs"], {
      cwd: here,
      env: { ...baseEnv, GITHUB_RUN_ID: "rem2", AREA: "populated", CELLS: "x0_y0", BATCH_SIZE: "1", ATTEMPTS_PER_CELL: "1", PROMPT_VERSION: "tile-gemini-v2-day-2x2", REMASTER: "1" },
      stdio: "pipe",
    });
    const ledgerLines = fs.readFileSync(path.join(T, "ledger.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l));
    assert.equal(ledgerLines.filter((r) => r.kind === "reroll").length, 0, "REMASTER=1 does not consume manual reroll slots");

    // Stitch to canonical cores
    execFileSync("node", ["stitch.mjs"], { cwd: here, env: baseEnv, stdio: "pipe" });

    // Test all 4 batch-jobs.mjs modes on m0_0
    for (const mode of ["upscale-z9", "aux", "night", "fg"]) {
      execFileSync("node", ["batch-jobs.mjs"], {
        cwd: here,
        env: { ...baseEnv, GITHUB_RUN_ID: `b_${mode}`, MODE: mode, AREA: "populated", BLOCKS: "m0_0" },
        stdio: "pipe",
      });
    }

    const hiresIdx = JSON.parse(fs.readFileSync(path.join(T, "stitched-2k", "index.json"), "utf8"));
    assert.equal(Object.keys(hiresIdx.cells).length, 4);
    const z9Meta = await sharp(path.join(T, "stitched-2k", "centro", "x0_y0.webp")).metadata();
    assert.equal(z9Meta.width, 1792);

    const auxIdx = JSON.parse(fs.readFileSync(path.join(T, "aux", "index.json"), "utf8"));
    assert.equal(Object.keys(auxIdx.cells).length, 4);
    const auxBuf = fs.readFileSync(path.join(T, "aux", "centro", "x0_y0.webp"));
    assert.equal(auxBuf.subarray(12, 16).toString("ascii"), "VP8L");

    const nightIdx = JSON.parse(fs.readFileSync(path.join(T, "night", "index.json"), "utf8"));
    assert.equal(Object.keys(nightIdx.cells).length, 4);

    const fgIdx = JSON.parse(fs.readFileSync(path.join(T, "fg", "index.json"), "utf8"));
    assert.deepEqual(fgIdx.blocks, ["m0_0"]);
    assert.deepEqual(fgIdx.processed_cells, ["x0_y0", "x0_y1", "x1_y0", "x1_y1"]);
    assert.ok(fs.existsSync(path.join(T, "fg", "centro", "x0_y0.webp")), "fg cutout emitted for m0_0 tl");
    const fgMeta = await sharp(path.join(T, "fg", "centro", "x0_y0.webp")).metadata();
    assert.equal(fgMeta.channels, 4, "fg cutout preserves alpha channel");

    // Re-running MODE=fg with m0_0 already in fgIdx.blocks skips it cleanly (--plan prints 0 queued)
    const planOut = execFileSync("node", ["batch-jobs.mjs", "--plan"], {
      cwd: here,
      env: { ...baseEnv, MODE: "fg", AREA: "populated", BLOCKS: "m0_0" },
      encoding: "utf8",
    });
    assert.ok(planOut.includes("0 queued"), "completed fg block skipped in plan");
    console.log("REMASTER=1 + batch-jobs (upscale-z9, aux, night, fg) mock E2E: PASS");

    // Verify RESUME_JOBS + non-zero exit guard when Gemini batch returns 0 succeeded items
    const dummy4k = await sharp({
      create: { width: 128, height: 128, channels: 3, background: { r: 200, g: 110, b: 70 } },
    }).png().toBuffer();
    let batchMode = "ok";
    let submitCount = 0;
    const mockSrv = http.createServer((req, res) => {
      const u = new URL(req.url, "http://127.0.0.1");
      if (req.method === "POST" && u.pathname.includes(":batchGenerateContent")) {
        submitCount++;
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({ name: "batches/empty-1", state: "JOB_STATE_PENDING" }));
        return;
      }
      if (req.method === "GET" && u.pathname.startsWith("/v1beta/batches/")) {
        const jobName = u.pathname.slice("/v1beta/".length);
        if (batchMode === "dl-fail" && jobName === "batches/fail-2") {
          res.writeHead(200, { "content-type": "application/json" });
          res.end(JSON.stringify({
            name: jobName,
            state: "JOB_STATE_FAILED",
            error: { code: 13, message: "job 2 failed" },
          }));
          return;
        }
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({
          name: jobName,
          state: "JOB_STATE_SUCCEEDED",
          dest: { fileName: "files/mock-resume-out" },
          batchStats: { requestCount: 1 },
        }));
        return;
      }
      if (req.method === "GET" && u.pathname.startsWith("/download/v1beta/")) {
        res.writeHead(200, { "content-type": "application/jsonl" });
        if (batchMode === "empty") {
          res.end("");
          return;
        }
        res.end(JSON.stringify({
          key: "m0_0",
          response: {
            candidates: [{ finishReason: "STOP", content: { parts: [{ inlineData: { mimeType: "image/png", data: dummy4k.toString("base64") } }] } }],
            usageMetadata: { promptTokenCount: 200, candidatesTokenCount: 3780, totalTokenCount: 3980 },
          },
        }) + "\n");
        return;
      }
      res.writeHead(404);
      res.end("not found");
    });
    const execFileAsync = promisify(execFile);
    await new Promise((r) => mockSrv.listen(0, "127.0.0.1", r));
    try {
      const mockBase = `http://127.0.0.1:${mockSrv.address().port}`;
      // Remove m0_0 outputs first so RESUME_JOBS proves it recreates them without submitting
      for (const id of ["x0_y0", "x1_y0", "x0_y1", "x1_y1"]) {
        fs.rmSync(path.join(T, "stitched-2k", "centro", `${id}.webp`), { force: true });
      }
      const resumePlan = execFileSync("node", ["batch-jobs.mjs", "--plan"], {
        cwd: here,
        env: { ...baseEnv, PIPELINE_MOCK: "0", GEMINI_BASE_URL: mockBase, GEMINI_API_KEY: "test-key", MODE: "upscale-z9", AREA: "populated", RESUME_JOBS: "batches/already-done-1" },
        encoding: "utf8",
      });
      assert.ok(resumePlan.includes("resuming 1 completed job(s): batches/already-done-1"));

      await execFileAsync("node", ["batch-jobs.mjs"], {
        cwd: here,
        env: { ...baseEnv, PIPELINE_MOCK: "0", GITHUB_RUN_ID: "resume-ok", GEMINI_BASE_URL: mockBase, GEMINI_API_KEY: "test-key", MODE: "upscale-z9", AREA: "populated", RESUME_JOBS: "batches/already-done-1" },
      });
      assert.equal(submitCount, 0, "RESUME_JOBS must not submit new batch jobs");
      assert.ok(fs.existsSync(path.join(T, "stitched-2k", "centro", "x0_y0.webp")), "RESUME_JOBS restored x0_y0.webp");
      const resRun = JSON.parse(fs.readFileSync(path.join(T, "runs", "batch-resume-ok-1.json"), "utf8"));
      assert.deepEqual(resRun.resumed_jobs, ["batches/already-done-1"]);
      assert.equal(resRun.written_cells, 4);

      batchMode = "empty";
      let threwOnEmpty = false;
      try {
        await execFileAsync("node", ["batch-jobs.mjs"], {
          cwd: here,
          env: { ...baseEnv, PIPELINE_MOCK: "0", GITHUB_RUN_ID: "empty-fail", GEMINI_BASE_URL: mockBase, GEMINI_API_KEY: "test-key", MODE: "upscale-z9", AREA: "populated", RESUME_JOBS: "batches/empty-1" },
        });
      } catch (e) {
        threwOnEmpty = e.code !== 0;
      }
      assert.ok(threwOnEmpty, "batch-jobs.mjs must exit non-zero when batch returns 0 rows");
      assert.ok(!fs.existsSync(path.join(T, "runs", "batch-empty-fail-1.json")), "empty failed batch must not write run ledger");

      // Partial failure after chunk 1 wrote tiles must still sync index.json & write partial run ledger
      for (const id of ["x0_y0", "x1_y0", "x0_y1", "x1_y1"]) {
        fs.rmSync(path.join(T, "stitched-2k", "centro", `${id}.webp`), { force: true });
      }
      fs.rmSync(path.join(T, "stitched-2k", "index.json"), { force: true });
      batchMode = "dl-fail";
      let threwOnPartial = false;
      try {
        await execFileAsync("node", ["batch-jobs.mjs"], {
          cwd: here,
          env: { ...baseEnv, PIPELINE_MOCK: "0", GITHUB_RUN_ID: "partial-fail", GEMINI_BASE_URL: mockBase, GEMINI_API_KEY: "test-key", MODE: "upscale-z9", AREA: "populated", RESUME_JOBS: "batches/already-done-1 batches/fail-2" },
        });
      } catch (e) {
        threwOnPartial = e.code !== 0;
      }
      assert.ok(threwOnPartial, "partial failure still exits non-zero");
      assert.ok(fs.existsSync(path.join(T, "stitched-2k", "index.json")), "partial outputs still rebuild stitched-2k/index.json");
      const partRun = JSON.parse(fs.readFileSync(path.join(T, "runs", "batch-partial-fail-1.json"), "utf8"));
      assert.equal(partRun.partial, true);
      assert.equal(partRun.written_cells, 4);
      assert.equal(partRun.gemini.calls, 1);
      assert.ok(partRun.gemini.cost_usd > 0, `partial ledger preserves streamed USD cost (got ${partRun.gemini.cost_usd})`);
      console.log("batch-jobs RESUME_JOBS + empty-output & partial-sync guards: PASS");
    } finally {
      mockSrv.close();
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}
