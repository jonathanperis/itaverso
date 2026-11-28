// Free self-test (no network, no keys): grid maths against the docs/grid.md test
// vectors, the tile order, and the seam / mosaic helpers on synthetic images.
import assert from "node:assert/strict";
import * as g from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { toneMatch, overlapMad, buildMosaic } from "./seams.mjs";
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
const raw = (b) => sharp(b, { raw: { width: W, height: W, channels: 3 } }).webp({ quality: 90 }).toBuffer();
const m = await buildMosaic([{ i: 0, j: 0, buf: await raw(left) }, { i: 1, j: 0, buf: await raw(toned.px) }], 0.25);
assert.equal(m.width, 2 * 224);
console.log("mosaic OK", m.width, "x", m.height);

// Procedural sea: neighbouring sea frames are identical in their overlap.
const { drawSea, SEA_IDS } = await import("./sea.mjs");
assert.ok(SEA_IDS.has("x2_y2") && !SEA_IDS.has("x0_y0"));
const s0 = drawSea(2, 2), s1 = drawSea(3, 2);
let diff = 0;
for (let y = 0; y < W; y += 7) for (let x = 896; x < W; x += 3) for (let c = 0; c < 3; c++) diff += Math.abs(s0[(y * W + x) * 3 + c] - s1[(y * W + x - 896) * 3 + c]);
assert.equal(diff, 0, "sea frames must agree in the overlap");
console.log("sea: procedural frames seamless,", SEA_IDS.size, "open-sea cells");
