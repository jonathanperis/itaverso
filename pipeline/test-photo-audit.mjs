// Free self-test of the photo audit (#149): synthetic images (alignment, an invented
// forest, a water swap), the satellite reprojection, the shared Google budget, and an
// end-to-end run in mock mode (no Google, no xAI). Run by test.mjs.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX, FRAME_PX, lonlatToPx } from "./grid.mjs";
import { CONFIG, auditCell, osmCore } from "./photo-audit.mjs";
import { suggestThresholds } from "./photometrics.mjs";
import { warpSatellite, mercToLonLat, pxToLonLat, satelliteClient } from "./satellite.mjs";
import { googleSpend } from "./budget.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const C = CELL_PX, F = FRAME_PX, M = (F - C) / 2;
let seed = 7;
const rnd = () => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed / 0x7fffffff; };
const img = (W, f) => { const b = Buffer.alloc(W * W * 3); for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) b.set(f(x, y).map((v) => Math.max(0, Math.min(255, Math.round(v)))), (y * W + x) * 3); return b; };
// a "town": grey streets every 120 px, blocks of red roofs with white walls, a green park
const town = (X, Y) => {
  const sx = ((X % 120) + 120) % 120, sy = ((Y % 120) + 120) % 120;
  if (sx < 14 || sy < 14) return [150, 150, 146];
  if (X > 500 && Y > 500) return [70, 140, 60];
  const hx = ((X % 40) + 40) % 40, hy = ((Y % 40) + 40) % 40;
  return hx < 8 || hy < 8 ? [240, 240, 235] : [150, 50, 40];
};
// a frame whose core is `core` shifted by (dx, dy), made photo-like
const photoOf = (core, dx, dy, bg = [42, 93, 110]) => img(F, (x, y) => {
  const cx = x - M - dx, cy = y - M - dy;
  if (cx < 0 || cy < 0 || cx >= C || cy >= C) return bg;
  const q = (cy * C + cx) * 3, n = (rnd() - 0.5) * 8;
  return [core[q] * 0.85 + 20 + n, core[q + 1] * 0.85 + 15 + n, core[q + 2] * 0.85 + 10 + n];
});
// an inland cell with no OSM water and no roads, so only the photo comparison counts
const noOsm = { water: new Uint8Array(C * C), road: new Uint8Array(C * C), waterA: new Float32Array(224 * 224), roadA: new Float32Array(224 * 224) };
// the same with OSM streets under the drawn town (full-res mask only), so roofs_no_road (#178) stays quiet
const townOsm = { ...noOsm, road: Uint8Array.from({ length: C * C }, (_, q) => (Math.floor(q / C) % 64 < 4 ? 1 : 0)) };

// alignment: the drawing is the render's core shifted by (12, -8) px; the audit finds it
{
  const core = img(C, (x, y) => town(x, y));
  const render = photoOf(core, 12, -8);
  const r = auditCell({ i: 0, j: 0, core, render, background: [42, 93, 110], osm: townOsm });
  assert.deepEqual(r.metrics.shift_px, [-12, 8], `shift ${r.metrics.shift_px}`);
  assert.ok(r.metrics.structure > 0.8 && r.metrics.structure > r.metrics.structure_unaligned, `structure ${r.metrics.structure} vs ${r.metrics.structure_unaligned}`);
  assert.ok(r.metrics.orientation > 0.6, `orientation ${r.metrics.orientation}`);
  assert.ok(r.metrics.land_water >= 0.99 && r.metrics.class_agreement > 0.8, JSON.stringify(r.metrics));
  assert.ok(r.metrics.invented < 0.01 && r.metrics.missing < 0.01 && r.metrics.dark === 0, JSON.stringify(r.metrics));
  assert.ok(!r.suspect, `a faithful drawing is not suspect: ${r.reasons}`);
  console.log(`photo audit: alignment ${r.metrics.shift_px} px, structure ${r.metrics.structure} (unaligned ${r.metrics.structure_unaligned}), score ${r.score}`);
}
// invented forest: the photo is plain forest, the drawing puts a town in a third of it
{
  const forestPhoto = img(F, () => [45 + (rnd() - 0.5) * 6, 80 + (rnd() - 0.5) * 6, 40 + (rnd() - 0.5) * 6]);
  const forest = (x, y) => [70 + 8 * Math.sin(x / 9), 140 + 8 * Math.cos(y / 11), 60];
  const invented = img(C, (x, y) => (x < 320 ? town(x, y) : forest(x, y)));
  const faithful = img(C, (x, y) => forest(x, y));
  const bad = auditCell({ i: 0, j: 0, core: invented, render: forestPhoto, background: [42, 93, 110], osm: noOsm });
  const good = auditCell({ i: 0, j: 0, core: faithful, render: forestPhoto, background: [42, 93, 110], osm: noOsm });
  assert.ok(bad.metrics.invented > 0.2 && bad.reasons.includes("invented"), `invented ${bad.metrics.invented} ${bad.reasons}`);
  assert.ok(good.metrics.invented === 0 && !good.reasons.includes("invented"), `faithful forest ${good.metrics.invented} ${good.reasons}`);
  assert.ok(bad.metrics.classes.vegetation.iou < good.metrics.classes.vegetation.iou && bad.score > good.score + 0.5, `scores ${bad.score} vs ${good.score}`);
  // missing blocks: the photo is the town, the drawing is forest
  const town2 = photoOf(img(C, (x, y) => town(x, y)), 0, 0);
  const miss = auditCell({ i: 0, j: 0, core: faithful, render: town2, background: [42, 93, 110], osm: noOsm });
  assert.ok(miss.metrics.missing > 0.2 && miss.reasons.includes("missing"), `missing ${miss.metrics.missing} ${miss.reasons}`);
  console.log(`photo audit: invented forest ${bad.metrics.invented} (faithful ${good.metrics.invented}), missing blocks ${miss.metrics.missing}`);
}
// water swap: water on the left of the photo, on the right of the drawing
{
  const photo = img(F, (x) => (x < F / 2 ? [40 + (rnd() - 0.5) * 4, 90, 110] : [45 + (rnd() - 0.5) * 6, 80, 40]));
  const water = [60, 170, 190], land = [70, 140, 60];
  const swapped = img(C, (x) => (x + M < F / 2 ? land : water));
  const same = img(C, (x) => (x + M < F / 2 ? water : land));
  const bad = auditCell({ i: 0, j: 0, core: swapped, render: photo, background: [42, 93, 110], osm: noOsm });
  const good = auditCell({ i: 0, j: 0, core: same, render: photo, background: [42, 93, 110], osm: noOsm });
  assert.ok(bad.metrics.land_water < 0.2 && bad.reasons.some((k) => k.startsWith("water_")), `swap ${bad.metrics.land_water} ${bad.reasons}`);
  assert.ok(good.metrics.land_water > 0.95 && !good.reasons.some((k) => k.startsWith("water_")), `same ${good.metrics.land_water} ${good.reasons}`);
  // a black blotch where the photo is bright land
  const blot = Buffer.from(same);
  for (let y = 300; y < 500; y++) for (let x = 600; x < 800; x++) blot.fill(6, (y * C + x) * 3, (y * C + x) * 3 + 3);
  const dk = auditCell({ i: 0, j: 0, core: blot, render: photo, background: [42, 93, 110], osm: noOsm });
  assert.ok(dk.reasons.includes("dark") && dk.metrics.dark > 0.03, `dark ${dk.metrics.dark}`);
  console.log(`photo audit: water swap land/water ${bad.metrics.land_water} (same ${good.metrics.land_water}), dark blotch ${dk.metrics.dark}`);
}
// satellite: a world painted in canvas coordinates comes back in place after Mercator and the grid inverse
{
  for (const [X, Y] of [[0, 0], [-56000, 3000], [36000, -15000]]) {
    const [lon, lat] = pxToLonLat(X, Y);
    const [x, y] = lonlatToPx(lon, lat, 0);
    assert.ok(Math.hypot(x - X, y - Y) < 0.01, `inverse at ${X},${Y}: ${x},${y}`);
  }
  const world = (X, Y) => [128 + 100 * Math.sin(X / 70), 128 + 100 * Math.cos(Y / 50), 128];
  const tile = async (z, tx, ty) => img(256, (x, y) => { const [lon, lat] = mercToLonLat(tx * 256 + x + 0.5, ty * 256 + y + 0.5, z); return world(...lonlatToPx(lon, lat, 0)); });
  const client = satelliteClient({ key: "k", cap: 40, mockTile: tile, log: () => {} });
  const { img: s, valid } = await warpSatellite(3, -2, 224, 4, 18, client.tile);
  let err = 0, n = 0;
  for (let v = 0; v < 224; v++) for (let u = 0; u < 224; u++) {
    const p = v * 224 + u;
    if (!valid[p]) continue;
    const w = world(3 * C - C / 2 + u * 4 + 2, -2 * C - C / 2 + v * 4 + 2);
    err += Math.abs(s[p * 3] - w[0]) + Math.abs(s[p * 3 + 1] - w[1]); n += 2;
  }
  assert.ok(n > 224 * 224 * 2 * 0.99 && err / n < 6, `satellite warp error ${err / n} over ${n / 2} px`);
  const before = client.counts.tiles;
  await warpSatellite(3, -2, 224, 4, 18, client.tile);
  assert.equal(client.counts.tiles, before, "tiles of a cell are fetched once per run");
  const capped = satelliteClient({ key: "k", cap: 3, mockTile: tile, log: () => {} });
  await warpSatellite(3, -2, 224, 4, 18, capped.tile);
  assert.ok(capped.counts.tiles === 3 && capped.counts.aborted > 0, `2D cap: ${JSON.stringify(capped.counts)}`);
  // a refusing API stops after 10 failures, and the key never reaches a message
  const msgs = [];
  const refusing = satelliteClient({ key: "SECRETKEY", cap: 100, log: (m) => msgs.push(m), fetchImpl: async () => ({ ok: false, status: 403, json: async () => ({ error: "key SECRETKEY refused" }) }) });
  for (let k = 0; k < 15; k++) await refusing.tile(18, k, 0);
  assert.ok(refusing.disabled && refusing.counts.tiles === 10 && msgs.every((m) => !m.includes("SECRETKEY")), `refusing: ${JSON.stringify(refusing.counts)}`);
  console.log(`satellite: warp error ${(err / n).toFixed(2)} levels, ${before} tiles for one cell, 2D cap and refusal stop OK`);
}
// budget: 3D roots and 2D tiles count toward the same cumulative estimate
{
  const s = googleSpend([{ google: { root_requests: 2, requests: 900 } }, { google: { root_requests: 1, tiles_2d: 1000 } }], { perRoot: 0.006, per2dTile: 0.0006, budgetUsd: 325 });
  assert.equal(s.roots, 3); assert.equal(s.tiles2d, 1000); assert.ok(Math.abs(s.usd - 0.618) < 1e-9, `usd ${s.usd}`);
}
// calibration: thresholds between good and bad samples
{
  const sg = suggestThresholds([{ metrics: { structure: 0.5, invented: 0.01 } }, { metrics: { structure: 0.4, invented: 0.02 } }],
    [{ metrics: { structure: 0.1, invented: 0.3 } }], CONFIG);
  assert.equal(sg.structure_min.suggested, 0.25); assert.equal(sg.structure_min.separable, true);
  assert.equal(sg.invented_max.suggested, 0.16);
}
// scoring: open-sea renders carry no structure deficit; a satellite sliver below the coverage floor is ignored
{
  const { scoreMetrics } = await import("./photometrics.mjs");
  const base = { structure: 0.01, orientation: 0, shift_px: [0, 0], land_water: 1, water_invented: 0, water_missing: 0, class_agreement: 1, invented: 0, missing: 0, dark: 0 };
  const sea = scoreMetrics({ ...base, render_background: 0.95 }, CONFIG), land = scoreMetrics({ ...base, render_background: 0 }, CONFIG);
  assert.ok(sea.parts.structure === 0 && !sea.suspect && land.parts.structure > 0.9 && land.reasons.includes("structure"), `${JSON.stringify(sea)} ${JSON.stringify(land)}`);
  const sliver = scoreMetrics({ ...base, render_background: 0.95, satellite: { coverage: 0.1, land_water: 0, vegetation: 0 } }, CONFIG);
  const full = scoreMetrics({ ...base, render_background: 0.95, satellite: { coverage: 0.9, land_water: 0, vegetation: 0 } }, CONFIG);
  assert.ok(!sliver.suspect && sliver.score === sea.score, `sliver ${JSON.stringify(sliver)}`);
  // config v2: satellite metrics are recorded but do not flag (thresholds 0); with thresholds set they do
  assert.ok(!full.reasons.includes("sat_land_water") && !full.reasons.includes("sat_vegetation"), `full ${full.reasons}`);
  const strict = { ...CONFIG, thresholds: { ...CONFIG.thresholds, sat_land_water_min: 0.8, sat_vegetation_min: 0.4 } };
  const fullStrict = scoreMetrics({ ...base, render_background: 0.95, satellite: { coverage: 0.9, land_water: 0, vegetation: 0 } }, strict);
  assert.ok(fullStrict.reasons.includes("sat_land_water") && fullStrict.reasons.includes("sat_vegetation"), `strict ${fullStrict.reasons}`);
  // houses where OSM has no road (#178): flagged on land, not with roads, not in sea cells
  const town = (roofs, road, extra = {}) => scoreMetrics({ ...base, render_background: 0, settlement: { roofs, road }, ...extra }, CONFIG).reasons.includes("roofs_no_road");
  assert.ok(town(0.1, 0), "roofs and no road");
  assert.ok(!town(0.1, 0.05), "roofs with OSM roads");
  assert.ok(!town(0.01, 0), "a few roofs");
  assert.ok(!town(0.1, 0, { osm_water_share: 0.9 }), "sea cell (kiosks)");
  // a mostly-water cell (OSM) skips the structure tests: its sea is procedural (#140)
  const water = scoreMetrics({ ...base, render_background: 0, osm_water_share: 0.9, shift_px: [32, 32] }, CONFIG);
  assert.ok(!water.reasons.includes("structure") && !water.reasons.includes("shift"), `water ${water.reasons}`);
  // and its skipped tests add nothing to the ranking score (Bugbot on #169)
  const waterMissing = scoreMetrics({ ...base, render_background: 0, osm_water_share: 0.9, missing: 0.9 }, CONFIG);
  assert.equal(waterMissing.parts.missing, 0, "water cell: missing part");
  assert.ok(!waterMissing.reasons.includes("missing"), `water missing ${waterMissing.reasons}`);
}
// OSM roads of a Centro cell
{
  const o = osmCore(0, 0);
  let road = 0;
  for (const v of o.road) road += v;
  assert.ok(road / (C * C) > 0.03, `OSM roads in the seed cell: ${road / (C * C)}`);
}

// end to end in mock mode: three cells, then a second run that finds nothing to do
{
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "itaverso-photo-audit-"));
  const T = path.join(dir, "tiles");
  fs.mkdirSync(path.join(T, "stitched", "centro"), { recursive: true });
  const cells = {};
  for (const [i, j] of [[0, 0], [1, 0], [0, 1]]) {
    const id = `x${i}_y${j}`;
    await sharp(img(C, (x, y) => town(i * C + x, j * C + y)), { raw: { width: C, height: C, channels: 3 } }).webp({ quality: 90 }).toFile(path.join(T, "stitched", "centro", `${id}.webp`));
    cells[id] = { i, j, area: "centro", file: `centro/${id}.webp`, status: "done", prompt_version: "tile-v1" };
  }
  fs.writeFileSync(path.join(T, "stitched", "index.json"), JSON.stringify({ version: "stitch-v2", cells }));
  const env = { ...process.env, PHOTO_AUDIT_MOCK: "1", TILES_DIR: dir, WORK_DIR: path.join(dir, "work"), AREAS: "centro", BATCH_SIZE: "2", MAX_CELLS: "10", GITHUB_RUN_ID: "", XAI_API_KEY: "" };
  delete env.GITHUB_STEP_SUMMARY;
  // the workflow's run inputs (e.g. CALIBRATE=1 on a calibration dispatch) must not leak into
  // this self-contained mock run
  for (const k of ["CELLS", "CALIBRATE", "REAUDIT", "SATELLITE", "MAX_GOOGLE_REQUESTS", "MAX_2D_TILE_REQUESTS", "MAX_SSE"]) delete env[k];
  const run = () => spawnSync(process.execPath, [path.join(here, "photo-audit.mjs")], { env, encoding: "utf8" });
  const r1 = run();
  assert.equal(r1.status, 0, r1.stdout + r1.stderr);
  const out = JSON.parse(fs.readFileSync(path.join(T, "qa", "photo-audit.json"), "utf8"));
  assert.equal(out.totals.cells, 3, r1.stdout);
  for (const id of Object.keys(cells)) {
    const m = out.cells[id].metrics;
    assert.deepEqual(m.shift_px, [-8, 4], `${id} shift ${m.shift_px}`);
    assert.ok(m.structure > 0.6 && m.satellite && m.satellite.coverage > 0.99 && m.satellite.land_water >= 0.9, `${id}: ${JSON.stringify(m)}`);
  }
  const runFile = fs.readdirSync(path.join(T, "runs"))[0];
  const rec = JSON.parse(fs.readFileSync(path.join(T, "runs", runFile), "utf8"));
  assert.ok(rec.kind === "photo-audit" && rec.xai.calls === 0 && rec.google.root_requests === 2 && rec.google.tiles_2d > 0 && rec.google.tiles_2d <= rec.google.cap_2d, JSON.stringify(rec.google));
  assert.ok(fs.readFileSync(path.join(T, "qa", "photo-audit.md"), "utf8").includes("OpenStreetMap"));
  assert.equal(fs.readdirSync(path.join(T, "qa", "photo-audit")).filter((f) => f.endsWith(".jpg")).length, 3);
  assert.ok(!fs.existsSync(path.join(dir, "work", "raw-audit")), "transient renders deleted");
  // a stale score (as if from older thresholds) is recomputed from the stored metrics on the next run
  const jf = path.join(T, "qa", "photo-audit.json"), stale = JSON.parse(fs.readFileSync(jf, "utf8"));
  const want = stale.cells.x0_y0.score;
  stale.cells.x0_y0.score = 99; stale.cells.x0_y0.reasons = ["stale"]; stale.cells.x0_y0.suspect = true;
  fs.writeFileSync(jf, JSON.stringify(stale));
  const r2 = run();
  assert.ok(r2.status === 0 && r2.stdout.includes("Nothing to audit"), r2.stdout);
  env.MAX_CELLS = "0";
  const r3 = run();
  assert.equal(r3.status, 0, r3.stdout + r3.stderr);
  const fresh = JSON.parse(fs.readFileSync(jf, "utf8")).cells.x0_y0;
  assert.ok(fresh.score === want && !fresh.reasons.includes("stale") && fresh.config === CONFIG.version, `rescored: ${JSON.stringify(fresh)}`);
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(`photo audit: mock end to end OK (3 cells, ${rec.google.tiles_2d} mock 2D tiles, 2 sessions, 0 xAI)`);
}
