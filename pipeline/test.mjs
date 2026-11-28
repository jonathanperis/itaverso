// Free self-test (no network, no keys): grid maths against the docs/grid.md test
// vectors, the tile order, and the seam / mosaic helpers on synthetic images.
import assert from "node:assert/strict";
import * as g from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { toneMatch, overlapMad } from "./seams.mjs";
import { Canvas, placeTile, readCore, coreMosaic, seamPolylines, placeSea } from "./stitch.mjs";
import sharp from "sharp";

const vectors = [
  [-46.78859, -24.18321, 0, 0.0, 0.0, 0, 0],
  [-46.78859, -24.18321, 10, -0.0, -28.3, 0, 0],
  [-46.78925, -24.18845, 0, -1393.1, 1326.9, -2, 1],
  [-46.8024, -24.19757, 0, -8041.5, 1913.0, -9, 2],
  [-46.82454, -24.20494, 0, -17466.1, 736.0, -19, 1],
  [-46.75329, -24.16198, 0, 17128.9, -681.4, 19, -1],
];
for (const [lon, lat, h, px, py, i, j] of vectors) {
  const [x, y] = g.lonlatToPx(lon, lat, h);
  assert.ok(Math.abs(x - px) < 0.06 && Math.abs(y - py) < 0.06, `px for ${lon},${lat}: ${x},${y}`);
  assert.deepEqual(g.pxToCell(x, y), [i, j]);
}
const cam = g.cellCamera(0, 0);
const near = (a, b, tol) => a.every((v, k) => Math.abs(v - b[k]) < tol);
assert.ok(near(cam.position, [3987631.046, -4243152.402, -2599352.996], 0.002), `position ${cam.position}`);
assert.ok(near(cam.direction, [-0.52758, 0.045223, 0.848301], 1e-6), `direction ${cam.direction}`);
assert.ok(near(cam.up, [0.355744, -0.895046, 0.26896], 1e-6), `up ${cam.up}`);
assert.equal(cam.frustumWidthM, 256);
assert.deepEqual(g.parseCellId(g.cellId(-2, 1)), [-2, 1]);
console.log("grid: test vectors OK");

const cells = loadCells();
const order = buildOrder(cells);
assert.equal(order.filter((c) => c.area === "centro").length, 37);
assert.equal(order.filter((c) => c.area === "sonhos-boca").length, 57);
assert.deepEqual([order[0].i, order[0].j], [0, 0]);
for (let k = 1; k < order.length; k++) assert.ok(order[k].dist >= order[k - 1].dist);
console.log("order: first 8 =", order.slice(0, 8).map((c) => c.id).join(" "));

// Seams: a tile that is the neighbour plus a colour cast should match after toning.
const W = 1024;
const mk = (f) => { const b = Buffer.alloc(W * W * 3); for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) { const k = (y * W + x) * 3; const v = f(x, y); b[k] = v[0]; b[k + 1] = v[1]; b[k + 2] = v[2]; } return b; };
const world = (X, Y) => [120 + 60 * Math.sin(X / 37), 140 + 50 * Math.cos(Y / 23), 100 + 40 * Math.sin((X + Y) / 51)];
const left = mk((x, y) => world(x, y));
const right = mk((x, y) => world(x + 896, y).map((v, c) => Math.min(255, v * 0.85 + (c === 0 ? 25 : 5))));
const before = overlapMad(right, [{ di: -1, dj: 0, px: left }]);
const toned = toneMatch(right, [{ di: -1, dj: 0, px: left }]);
const after = overlapMad(toned.px, [{ di: -1, dj: 0, px: left }]);
assert.ok(after < before / 3, `tone match: ${before} -> ${after}`);
console.log(`seams: overlap MAD ${before.toFixed(1)} -> ${after.toFixed(1)}`);

// Stitcher: the right frame has a colour cast that drifts along y and a 3 px shift; after
// placing both, the cores must meet without a tone step at the shared core edge.
{
  const cast = mk((x, y) => world(x + 896 + 3, y).map((v, c) => Math.min(255, v * (0.8 + 0.15 * (y / W)) + (c === 0 ? 30 : 8))));
  const cv = new Canvas();
  placeTile(cv, 0, 0, left);
  const meta = placeTile(cv, 1, 0, cast);
  assert.ok(meta.seams.left && meta.seams.left.cost !== null, "left seam found");
  assert.ok(!meta.seams.right, "no seam where nothing overlaps");
  // the left neighbour's frame also covers the corner ends of the top and bottom strips
  for (const s of ["top", "bottom"]) assert.ok(!meta.seams[s] || meta.seams[s].overlap_share <= 0.13, `${s}: corner only`);
  for (const k of meta.seams.left.cut) if (k !== null) assert.ok(k >= 14 && k <= 113, `cut inside the overlap: ${k}`);
  const a = readCore(cv, 0, 0), b = readCore(cv, 1, 0);
  // low-frequency error: 32 px block means of the stitched canvas vs the world, in the
  // 128 px around the shared core edge (canvas x 384..512) and inside the right core
  const blockErr = (x0, w, src) => {
    let e = 0, n = 0;
    for (let by = 0; by < 896; by += 32) for (let bx = x0; bx < x0 + w; bx += 32) for (let c = 0; c < 3; c++) {
      let sv = 0, sw = 0;
      for (let y = by; y < by + 32; y++) for (let x = bx; x < bx + 32; x++) { sv += src(x, y)[c]; sw += world(x + 512, y + 64)[c]; }
      e += Math.abs(sv - sw) / 1024; n++;
    }
    return e / n;
  };
  const stitched = (x, y) => { const core = x < 448 ? a : b, cx = x < 448 ? x + 448 : x - 448; const q = (y * 896 + cx) * 3; return [core[q], core[q + 1], core[q + 2]]; };
  const unstitched = (x, y) => { if (x < 448) { const q = ((y + 64) * W + x + 512) * 3; return [left[q], left[q + 1], left[q + 2]]; } const q = ((y + 64) * W + x - 384) * 3; return [cast[q], cast[q + 1], cast[q + 2]]; };
  const before = blockErr(384, 128, unstitched), after = blockErr(384, 128, stitched);
  assert.ok(after < 3 && after < before / 4, `low-frequency error at the core edge: ${before} -> ${after}`);
  console.log(`stitch: low-frequency error at the core edge ${before.toFixed(1)} -> ${after.toFixed(1)}, seam cost ${meta.seams.left.cost}`);
  assert.ok(seamPolylines(1, 0, meta.seams).length >= 1);
  const m = await coreMosaic([{ i: 0, j: 0, rgb: a }, { i: 1, j: 0, rgb: b }], 0.25);
  assert.equal(m.width, 2 * 224);
  // canvas: a region written with a mask leaves the rest unfilled
  const r = cv.read(-2000, -2000, 10, 10);
  assert.ok(r.filled.every((v) => v === 0));
}

// Procedural sea: neighbouring sea frames are identical in their overlap.
const { drawSea, SEA_IDS } = await import("./sea.mjs");
assert.ok(SEA_IDS.has("x2_y2") && !SEA_IDS.has("x0_y0"));
const s0 = drawSea(2, 2), s1 = drawSea(3, 2);
let diff = 0;
for (let y = 0; y < W; y += 7) for (let x = 896; x < W; x += 3) for (let c = 0; c < 3; c++) diff += Math.abs(s0[(y * W + x) * 3 + c] - s1[(y * W + x - 896) * 3 + c]);
assert.equal(diff, 0, "sea frames must agree in the overlap");
console.log("sea: procedural frames seamless,", SEA_IDS.size, "open-sea cells");
// The blended sea leaves sand on the canvas alone and replaces water.
{
  const cv = new Canvas();
  const sand = mk(() => [228, 200, 140]);
  placeTile(cv, 2, 1, sand);
  placeSea(cv, 2, 2, null);
  const core = readCore(cv, 2, 1);
  assert.deepEqual([...core.slice((800 * 896 + 400) * 3, (800 * 896 + 400) * 3 + 3)], [228, 200, 140], "sand kept");
  // also right at the edge of the sand frame, where the canvas ends inside the sea region
  const edge = cv.read(2 * 896 - 448, 896 + 511, 1, 1).rgb;
  assert.deepEqual([...edge], [228, 200, 140], "sand kept at the canvas edge");
  const seaCore = readCore(cv, 2, 2);
  assert.ok(seaCore[(448 * 896 + 448) * 3 + 2] > seaCore[(448 * 896 + 448) * 3], "sea is blue-green");
  console.log("sea blend: sand kept, water replaced");
}
// River colour: water inside the OSM river mask turns greener and darker; land and
// water far from the river do not change.
{
  const { RIVER_IDS, recolourRiver, riverPolygonMask } = await import("./river.mjs");
  assert.ok(RIVER_IDS.has("x-4_y-1") && !RIVER_IDS.has("x3_y-2"));
  const turq = mk((x) => (x < 512 ? [40, 170, 190] : [60, 140, 50])); // left water, right forest
  const r = recolourRiver(-4, -1, turq);
  const poly = riverPolygonMask(-4, -1);
  let inRiver = -1;
  for (let q = 0; q < W * W; q++) if (poly[q] && q % W < 400) { inRiver = q; break; }
  assert.ok(inRiver >= 0, "river polygon in x-4_y-1");
  const [R, G, B] = [r.px[inRiver * 3], r.px[inRiver * 3 + 1], r.px[inRiver * 3 + 2]];
  assert.ok(G > B && R + G + B < 400, `river water greener and darker: ${[R, G, B]}`);
  for (let q = 0; q < W * W; q += 997) if (q % W > 600) assert.deepEqual([...r.px.slice(q * 3, q * 3 + 3)], [60, 140, 50], "forest unchanged");
  assert.equal(recolourRiver(3, -2, turq), null);
  // a frame entirely inside a large water polygon (no vertex near it) is fully masked
  const { prepareWater } = await import("./river.mjs");
  const big = prepareWater([[[-20000, -20000], [20000, -20000], [20000, 20000], [-20000, 20000], [-20000, -20000]]]);
  const full = riverPolygonMask(3, -2, big);
  assert.equal(full.reduce((s, v) => s + v, 0), W * W, "frame inside a large polygon gets a full mask");
  // the mouth fade is continuous across the river's banks: neighbouring pixels on either
  // side of the polygon edge near the mouth get nearly the same factor
  {
    const { mouthFactor, RIVER: RV } = await import("./river.mjs");
    const [ax, ay, bx, by] = RV.mouth_px.find((s) => s[0] > -3000 && s[0] < 0);
    const mx = (ax + bx) / 2, my = (ay + by) / 2;
    const ci = Math.floor(mx / 896 + 0.5), cj = Math.floor(my / 896 + 0.5);
    const fac = mouthFactor(ci, cj), bin = riverPolygonMask(ci, cj);
    let edges = 0, worst = 0;
    for (let y = 1; y < W - 1; y++) for (let x = 1; x < W - 1; x++) {
      const q = y * W + x;
      if (bin[q] === bin[q + 1] || fac[q] === 1 && fac[q + 1] === 1) continue;
      edges++; worst = Math.max(worst, Math.abs(fac[q] - fac[q + 1]));
    }
    assert.ok(edges > 0 && worst < 0.1, `mouth fade jumps across a bank edge: ${worst} over ${edges} edges`);
    // and nowhere in the frame, including past the ends of the mouth chain and at joints
    let step = 0;
    for (let y = 0; y < W - 1; y++) for (let x = 0; x < W - 1; x++) {
      const q = y * W + x;
      step = Math.max(step, Math.abs(fac[q] - fac[q + 1]), Math.abs(fac[q] - fac[q + W]));
    }
    assert.ok(step < 0.05, `mouth fade has a step of ${step} between neighbouring pixels`);
    // pixels on both sides of the line extended past the first segment's start
    const ux = (bx - ax) / Math.hypot(bx - ax, by - ay), uy = (by - ay) / Math.hypot(bx - ax, by - ay);
    const fx0 = ci * 896 - 512, fy0 = cj * 896 - 512;
    const at = (X, Y) => fac[Math.round(Y - fy0) * W + Math.round(X - fx0)];
    for (const tt of [10, 30, 60]) {
      const Px = ax - tt * ux, Py = ay - tt * uy;
      const l = at(Px + 2 * uy, Py - 2 * ux), r = at(Px - 2 * uy, Py + 2 * ux);
      if (l !== undefined && r !== undefined) assert.ok(Math.abs(l - r) < 0.08, `past the chain end (${tt} px): ${l} vs ${r}`);
    }
    const n = Math.hypot(bx - ax, by - ay), X = Math.round(mx - (ci * 896 - 512)), Y = Math.round(my - (cj * 896 - 512));
    const inl = fac[(Y + Math.round(30 * (bx - ax) / n)) * W + X - Math.round(30 * (by - ay) / n)];
    console.log(`river mouth: largest factor step across a bank ${worst.toFixed(3)} (${edges} edge pixels), anywhere ${step.toFixed(3)}, 30 px seaward ${inl.toFixed(2)}`);
  }
  console.log(`river: water ${[40, 170, 190]} -> ${[R, G, B]}, ${r.changed_share} of the frame recoloured`);
}
// QA: kept-candidate file names
{
  const { parseCandidate } = await import("./qa.mjs");
  assert.deepEqual(parseCandidate("x-7_y-1__tile-v4__46200000000-1__a2.webp"), { cell: "x-7_y-1", prompt_version: "tile-v4", run_id: "46200000000-1", attempt: 2 });
  assert.deepEqual(parseCandidate("x-2_y2__tile-v3-noref__46104441462-1.webp"), { cell: "x-2_y2", prompt_version: "tile-v3-noref", run_id: "46104441462-1", attempt: null });
  assert.equal(parseCandidate("x-2_y2.webp"), null);
  assert.deepEqual(parseCandidate("x1_y0__tile-v4__46200000000-1__a1__dup1795843535939.webp"), { cell: "x1_y0", prompt_version: "tile-v4", run_id: "46200000000-1", attempt: 1 });
  assert.deepEqual(parseCandidate("x1_y0__tile-v4__46200000000-1__dup1795843535939.webp"), { cell: "x1_y0", prompt_version: "tile-v4", run_id: "46200000000-1", attempt: null });
  const { rerollCounts } = await import("./coverage.mjs");
  const rr = rerollCounts([{ kind: "reroll", cell: "a", phase: 2 }, { kind: "reroll", cell: "a", phase: 2 }, { kind: "reroll_released", cell: "a", phase: 2 },
    { kind: "reroll", cell: "a", phase: 6 }, { kind: "call", cell: "a", phase: 2 }]);
  assert.equal(rr.get("a|2"), 1); assert.equal(rr.get("a|6"), 1);
  console.log("qa: candidate names and re-roll counts OK");
}
