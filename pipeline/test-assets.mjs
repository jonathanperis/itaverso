// Free unit + PIPELINE_MOCK=1 E2E tests for generate-assets.mjs (#264 sprites, #265 landmarks/cutouts/UI/og).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { normalizeSvg, finalizeSpriteSheet, buildShadowRowFromHeadings, ensureCompassIds } from "./generate-assets.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));

// 1. SVG hygiene checks (#265)
{
  assert.throws(
    () => normalizeSvg(`<svg><image href="data:image/png;base64,AAA"/></svg>`, { label: "bad" }),
    /vector hygiene/i,
  );
  assert.throws(
    () => normalizeSvg(`<svg><circle cx="16" cy="16" r="8"/></svg>`, { requiredIds: ["compass-rose"], label: "compass" }),
    /missing required vector element/i,
  );
  const comp = normalizeSvg(ensureCompassIds(`<svg viewBox="0 0 32 32"><text x="16" y="5">N</text><path d="M16 4L20 20"/></svg>`), {
    requiredIds: ["compass-rose", "compass-n"],
    maxBytes: 3072,
    label: "compass",
  });
  assert.ok(comp.bytes < 3072);
  console.log("assets SVG hygiene & compass ID enforcement: OK");
}

// 2. Sprite RGBA finalization & Row-8 plane shadow silhouette synthesis (#264)
{
  const w = 512, h = 512;
  const rgba = Buffer.alloc(w * h * 4);
  for (let y = 100; y < 380; y++) for (let x = 100; x < 380; x++) {
    const k = (y * w + x) * 4;
    rgba[k] = 200; rgba[k + 1] = 105; rgba[k + 2] = 61; rgba[k + 3] = 255;
  }
  const pngIn = await sharp(rgba, { raw: { width: w, height: h, channels: 4 } }).png().toBuffer();
  const sheet = await finalizeSpriteSheet(pngIn, { width: 512, height: 512, palettePng: true });
  assert.ok(sheet.bytes <= 65_000, `beach sheet <= 65 KB, got ${sheet.bytes}`);

  const cols = 6, rowsNoShadow = 8, cell = 64;
  const planeRgba = Buffer.alloc(cols * rowsNoShadow * cell * cell * 4);
  // Put opaque pixels inside row 2, col 0
  for (let y = 2 * cell + 16; y < 2 * cell + 48; y++) for (let x = 16; x < 48; x++) {
    const k = (y * (cols * cell) + x) * 4;
    planeRgba[k] = 220; planeRgba[k + 1] = 220; planeRgba[k + 2] = 220; planeRgba[k + 3] = 255;
  }
  const withShadow = await buildShadowRowFromHeadings(planeRgba, cols, rowsNoShadow, cell);
  const shOff = ((8 * cell + 32) * (cols * cell) + 32) * 4;
  assert.equal(withShadow[shOff + 3], 255, "Row 8 plane shadow silhouette copied from heading row");
  console.log("assets sprite quantization & plane shadow row: OK");
}

// 3. Full PIPELINE_MOCK=1 E2E generation across sprites, ui, landmark, and cutout suites
{
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "itaverso-assets-e2e-"));
  const tilesDir = path.join(tmp, "tiles-out");
  const T = path.join(tilesDir, "tiles");
  fs.mkdirSync(path.join(T, "stitched", "centro"), { recursive: true });
  // Seed one canonical stitched core to verify landmark conditioning lookup
  await sharp({ create: { width: 896, height: 896, channels: 3, background: { r: 210, g: 140, b: 95 } } })
    .webp({ quality: 85 })
    .toFile(path.join(T, "stitched", "centro", "x0_y0.webp"));

  try {
    const envBase = {
      ...process.env,
      PIPELINE_MOCK: "1",
      TILES_DIR: tilesDir,
      OUT_DIR: path.join(tmp, "out"),
      MAX_CALLS: "80",
      MAX_USD: "15",
    };

    // Sprites suite (#264)
    execFileSync("node", ["generate-assets.mjs"], { cwd: here, env: { ...envBase, SUITE: "sprites" }, stdio: "pipe" });
    for (const [f, ew, eh, maxB] of [
      ["beach.png", 512, 512, 65000],
      ["beach_low.png", 256, 256, 65000],
      ["beach_props.png", 512, 512, 65000],
      ["ships.png", 896, 1024, null],
      ["ships_low.png", 448, 512, null],
      ["planes.png", 768, 1152, null],
      ["planes_low.png", 384, 576, null],
      ["easter_eggs.png", 1024, 512, null],
      ["easter_eggs_low.png", 512, 256, null],
      ["sant_ana.png", 512, 512, null],
      ["reveillon.png", 512, 512, null],
    ]) {
      const p = path.join(tmp, "out", "sprites", f);
      const m = await sharp(p).metadata();
      assert.equal(m.width, ew, `${f} width ${m.width} == ${ew}`);
      assert.equal(m.height, eh, `${f} height ${m.height} == ${eh}`);
      assert.equal(m.channels, 4, `${f} RGBA alpha`);
      if (maxB) assert.ok(fs.statSync(p).size <= maxB, `${f} size <= ${maxB}`);
    }

    // UI suite (#265)
    execFileSync("node", ["generate-assets.mjs"], { cwd: here, env: { ...envBase, SUITE: "ui" }, stdio: "pipe" });
    const compassSvg = fs.readFileSync(path.join(tmp, "out", "ui", "compass.svg"), "utf8");
    assert.ok(compassSvg.includes('id="compass-rose"') && compassSvg.includes('id="compass-n"'));
    const ogMeta = await sharp(path.join(tmp, "out", "ui", "og-image.jpg")).metadata();
    assert.equal(ogMeta.width, 1200);
    assert.equal(ogMeta.height, 630);
    assert.ok(fs.existsSync(path.join(tmp, "out", "ui", "icon-maskable-512.png")));

    // Landmark (LIMIT=1 seeded on x0_y0) & Cutout (LIMIT=1)
    execFileSync("node", ["generate-assets.mjs"], { cwd: here, env: { ...envBase, SUITE: "landmarks", LIMIT: "1" }, stdio: "pipe" });
    const man = JSON.parse(fs.readFileSync(path.join(tmp, "out", "manifest.json"), "utf8"));
    assert.equal(man.results[0].stitchedSeed, true, "Landmark seeded from stitched/centro/x0_y0.webp");
    for (const f of ["L0.webp", "L1.webp", "L2.webp", "thumb.webp"]) {
      assert.ok(fs.existsSync(path.join(tmp, "out", "landmarks", "matriz-santana", f)));
    }
    execFileSync("node", ["generate-assets.mjs"], { cwd: here, env: { ...envBase, SUITE: "cutouts", LIMIT: "1" }, stdio: "pipe" });
    const cutMeta = await sharp(path.join(tmp, "out", "cutouts", "praia-pescadores.webp")).metadata();
    assert.equal(cutMeta.width, 512);
    assert.equal(cutMeta.channels, 4);
    const thumbMeta = await sharp(path.join(tmp, "out", "cutouts", "praia-pescadores-thumb.webp")).metadata();
    assert.equal(thumbMeta.width, 40);

    console.log("assets PIPELINE_MOCK=1 E2E (sprites, ui, landmarks, cutouts): PASS");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}
