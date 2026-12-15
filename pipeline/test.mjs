// Free self-test (no network, no keys): grid maths against the docs/grid.md test
// vectors, the tile order, and the seam / mosaic helpers on synthetic images.
import assert from "node:assert/strict";
import fs from "node:fs";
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

// coreOnly (#178 spot 4): a sea cell's frame margin never paints over the neighbour already drawn
{
  const flat = (v) => new Uint8Array(1024 * 1024 * 3).fill(v);
  const run = (coreOnly) => {
    const cv = new Canvas();
    placeTile(cv, 0, 0, flat(60), { tone: false });
    placeTile(cv, 0, 1, flat(200), { tone: false, coreOnly });
    // the bottom 64 px of cell (0, 0)'s core: global y 448 - 64 .. 448
    const { rgb } = cv.read(-448, 448 - 64, 896, 64);
    let mx = 0;
    for (const v of rgb) if (v > mx) mx = v;
    return mx;
  };
  assert.equal(run(true), 60, "coreOnly keeps the neighbour's pixels");
  assert.ok(run(false) > 60, "without coreOnly the margin blends in (control)");
  console.log("coreOnly: a sea cell's margin leaves its neighbour untouched");
}

// Canvas paging (#176): a canvas bounded to 1 MB (16 blocks) pages blocks out to its file and
// back, and reads exactly what an unbounded one does, after the same random writes
{
  let seed = 7;
  const r = () => ((seed = (seed * 1103515245 + 12345) >>> 0) / 2 ** 32);
  const free = new Canvas({ maxMB: 0 }), bound = new Canvas({ maxMB: 1 });
  for (let k = 0; k < 60; k++) {
    const x0 = Math.floor(r() * 3000) - 1500, y0 = Math.floor(r() * 3000) - 1500, w = 1 + Math.floor(r() * 400), h = 1 + Math.floor(r() * 400);
    const rgb = Uint8Array.from({ length: w * h * 3 }, () => Math.floor(r() * 256));
    const mask = k % 3 ? null : Uint8Array.from({ length: w * h }, () => (r() > 0.5 ? 1 : 0));
    free.write(x0, y0, w, h, rgb, mask); bound.write(x0, y0, w, h, rgb, mask);
  }
  assert.ok(bound.paged.out > 0 && bound.blocks.size <= 16, `paged ${JSON.stringify(bound.paged)}, ${bound.blocks.size} in memory`);
  const a = free.read(-1600, -1600, 3400, 3400), b = bound.read(-1600, -1600, 3400, 3400);
  assert.ok(Buffer.from(a.rgb).equals(Buffer.from(b.rgb)) && Buffer.from(a.filled).equals(Buffer.from(b.filled)), "paged canvas reads the same");
  assert.ok(bound.paged.in > 0);
  // the exit hook holds only the page file (a dropped canvas must not stay pinned) and goes on close
  const hooks = process.listenerCount("exit");
  bound.close();
  assert.equal(process.listenerCount("exit"), hooks - 1, "close removes the exit hook");
  assert.ok(!fs.existsSync(bound.file), "page file deleted");
  console.log(`canvas paging: ${bound.paged.out} blocks out, ${bound.paged.in} in, identical`);
}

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
  // river mouth (x-2_y1, Boca da Barra): the teal weight has no step anywhere, and sea
  // further than 150 px from any river water gets none
  {
    const { riverMask, waterBinary } = await import("./river.mjs");
    const [ci, cj] = [-2, 1], M = 160, S = W + 2 * M, X0 = ci * 896 - 512 - M, Y0 = cj * 896 - 512 - M;
    const m = riverMask(ci, cj);
    let step = 0;
    for (let y = 0; y < W - 1; y++) for (let x = 0; x < W - 1; x++) {
      const q = y * W + x;
      step = Math.max(step, Math.abs(m[q] - m[q + 1]), Math.abs(m[q] - m[q + W]));
    }
    assert.ok(step < 0.05, `river weight steps by ${step} between neighbouring pixels`);
    // water within 150 px: dilate the binary water mask of a larger square by 150 px
    const B = waterBinary(X0, Y0, S);
    const near = new Uint8Array(S * S), R = 150;
    for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) if (B[y * S + x]) {
      // cheap dilation: mark a disc only from water pixels on the edge of the water
      if (x > 0 && x < S - 1 && y > 0 && y < S - 1 && B[y * S + x - 1] && B[y * S + x + 1] && B[(y - 1) * S + x] && B[(y + 1) * S + x]) { near[y * S + x] = 1; continue; }
      for (let dy = -R; dy <= R; dy += 2) for (let dx = -R; dx <= R; dx += 2) {
        if (dx * dx + dy * dy > R * R) continue;
        const X = x + dx, Y = y + dy; if (X >= 0 && Y >= 0 && X < S && Y < S) near[Y * S + X] = 1;
      }
    }
    let far = 0;
    for (let y = 0; y < W; y += 3) for (let x = 0; x < W; x += 3) if (m[y * W + x] > 0.001 && !near[(y + M) * S + x + M]) far++;
    assert.equal(far, 0, `${far} pixels more than 150 px from river water get teal`);
    console.log(`river mouth: largest step of the teal weight ${step.toFixed(3)}, none beyond 150 px of river water`);
  }
  console.log(`river: water ${[40, 170, 190]} -> ${[R, G, B]}, ${r.changed_share} of the frame recoloured`);
}
// Water from OSM (#138): OSM sea mask, river colour, composite and audit.
{
  const { seaBinary } = await import("./osmwater.mjs");
  const { compositeWater, classifyCore, cellWater, isCellWet, offsetSampler, isWater, isForeign } = await import("./water.mjs");
  const { beachLine } = await import("./beach.mjs");
  const { seaPixel, riverPixel } = await import("./sea.mjs");
  const { auditCore, osmCell } = await import("./audit.mjs");
  for (const [ci, cj] of [[0, 0], [0, -2], [-4, -1], [-2, 1], [-58, 4], [-57, 4], [-30, 2], [2, 2], [8, 1]]) {
    assert.equal(isCellWet(ci, cj), Boolean(cellWater(ci, cj)), `isCellWet parity at (${ci},${cj})`);
  }
  // the Matriz is land, the open sea off the centre (x2_y2) is sea, Boca da Barra's mouth is near the line
  assert.equal(seaBinary(0, 0, 1, 1)[0], 0, "Matriz on land");
  assert.equal(seaBinary(2 * 896, 2 * 896, 1, 1)[0], 1, "x2_y2 at sea");
  // river water is a darker, greener teal than the sea at the same place
  for (const [X, Y] of [[-1400, 1300], [-51000, 3600], [5000, 2500]]) {
    const sv = seaPixel(X, Y, Y - 400), rv = riverPixel(X, Y), lum = (c) => 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    assert.ok(lum(rv) < lum(sv) - 10 && rv[1] / rv[2] > sv[1] / sv[2], `river ${rv.map(Math.round)} vs sea ${sv.slice(0, 3).map(Math.round)}`);
  }
  // two coast cells drawn with invented land (green, roofs) all over the sea: x-58_y4, x-57_y4
  const land = mk((x, y) => ((x >> 5) + (y >> 5)) % 2 ? [70, 150, 60] : [200, 90, 60]);
  const build = () => { const cv = new Canvas(); placeTile(cv, -58, 4, land, { tone: false }); placeTile(cv, -57, 4, land, { tone: false }); return cv; };
  const cellIdOf = (i, j) => g.cellId(i, j);
  const run = (order) => {
    const cv = build();
    const classes = new Map([[-58, 4], [-57, 4]].map(([i, j]) => [g.cellId(i, j), classifyCore(cv, i, j)]));
    for (const [i, j] of order) compositeWater(cv, i, j, { classes, cellIdOf });
    return [readCore(cv, -58, 4), readCore(cv, -57, 4)];
  };
  const [a1, b1] = run([[-58, 4], [-57, 4]]), [a2, b2] = run([[-57, 4], [-58, 4]]);
  assert.ok(Buffer.compare(Buffer.from(a1), Buffer.from(a2)) === 0 && Buffer.compare(Buffer.from(b1), Buffer.from(b2)) === 0, "composite does not depend on cell order");
  const osm = osmCell(-57, 4), cw = cellWater(-57, 4), raw57 = readCore(build(), -57, 4);
  let wet = 0, dry = 0, landKept = 0, landN = 0;
  for (let y = 0; y < 896; y += 5) for (let x = 0; x < 896; x += 5) {
    const q = (y + 256) * osm.S + x + 256, p = (y * 896 + x) * 3, [r, gg, b] = [b1[p], b1[p + 1], b1[p + 2]];
    if (cw.dist[(y + 256) * cw.S + x + 256] > 240) { wet++; if (isWater(r, gg, b) || !isForeign(r, gg, b)) dry++; }
    const bl = beachLine(-57 * 896 - 448 + x); // a beach line may lie landward of OSM's (#217)
    if (!osm.water[q] && !(bl && 4 * 896 - 448 + y > bl.y - bl.fill - 60)) { landN++; if (r === raw57[p] && gg === raw57[p + 1] && b === raw57[p + 2]) landKept++; }
  }
  assert.ok(wet > 1000 && dry === wet, `offshore pixels are water after the composite: ${dry}/${wet}`);
  assert.ok(landN > 0 && landKept === landN, `land kept: ${landKept}/${landN}`);
  // the shared core edge: no step larger than the procedural water's own texture
  let edge = 0, inner = 0;
  for (let y = 600; y < 896; y++) {
    const pa = (y * 896 + 895) * 3, pb = (y * 896) * 3, pc = (y * 896 + 894) * 3;
    for (let c = 0; c < 3; c++) { edge += Math.abs(a1[pa + c] - b1[pb + c]); inner += Math.abs(a1[pa + c] - a1[pc + c]); }
  }
  assert.ok(edge < inner * 1.6 + 300, `seam at the shared edge: ${edge} vs ${inner} inside`);
  // audit: the invented land is caught before, gone after
  const before = auditCore(-57, 4, raw57, osm), after = auditCore(-57, 4, b1, osm);
  assert.ok(before.suspect && before.metrics.land_offshore > 0.3, `audit before: ${JSON.stringify(before.metrics)}`);
  assert.ok(!after.reasons.includes("land_offshore"), `audit after: ${JSON.stringify(after.metrics)}`);
  // umbrellas on a drawn beach seaward of the OSM line stay (#149, x-6_y2); a house there is still
  // replaced, also when its roof and surroundings are roof-coloured rather than sand
  {
    // off the beach-line stretches, where the near-zone rule still decides
    const { coastPy } = await import("./sea.mjs");
    const bi = 8, bj = Math.floor((coastPy(8 * 896) + 448) / 896);
    const bw = cellWater(bi, bj);
    const run2 = (paint) => {
      const cv = new Canvas();
      placeTile(cv, bi, bj, mk(paint), { tone: false });
      const raw = Uint8Array.from(readCore(cv, bi, bj));
      compositeWater(cv, bi, bj, { classes: new Map([[g.cellId(bi, bj), classifyCore(cv, bi, bj)]]), cellIdOf });
      return [raw, readCore(cv, bi, bj)];
    };
    const share = ([raw, done], pick) => {
      let n = 0, moved = 0;
      for (let y = 60; y < 836; y++) for (let x = 60; x < 836; x++) {
        const d = bw.dist[(y + 256) * bw.S + x + 256], p = (y * 896 + x) * 3;
        if (d < 30 || d > 110 || bw.river[(y + 256) * bw.S + x + 256] > 0 || !pick(x + 64, y + 64)) continue;
        n++;
        if (Math.abs(done[p] - raw[p]) + Math.abs(done[p + 1] - raw[p + 1]) + Math.abs(done[p + 2] - raw[p + 2]) > 12) moved++;
      }
      return [n, moved / n];
    };
    const sandC = [230, 195, 120];
    const dot = (x, y) => (x % 120 - 60) ** 2 + (y % 120 - 60) ** 2 < 64;
    const [n1, umb] = share(run2((x, y) => dot(x, y) ? [40, 70, 60] : sandC), () => true);
    assert.ok(n1 > 1000 && umb < 0.005, `small objects on a drawn beach kept: ${umb}`);
    const box = (x, y) => x % 200 < 80 && y % 200 < 80, core = (x, y) => x % 200 > 8 && x % 200 < 72 && y % 200 > 8 && y % 200 < 72;
    const [n2, house] = share(run2((x, y) => box(x, y) ? [70, 110, 60] : sandC), core);
    assert.ok(n2 > 300 && house > 0.97, `a house-sized object on the beach is replaced: ${house}`);
    const [n3, roofs] = share(run2((x, y) => dot(x, y) ? [40, 70, 60] : [220, 140, 90]), dot);
    assert.ok(n3 > 100 && roofs > 0.9, `objects among roofs are replaced: ${roofs}`);
  }
  // one beach line (#217): seaward of it houses become sea, landward drawn sea becomes sand, a thin
  // drain and dry sand stay; the line is continuous and neighbouring cores agree on their edge
  {
    const { isBeach, isShallows } = await import("./water.mjs");
    let prevL = null;
    for (let X = -66 * 896; X < 43 * 896; X += 1) { const l = beachLine(X); if (l && prevL) assert.ok(Math.abs(l.y - prevL.y) < 6 && Math.abs(l.w - prevL.w) < 0.05, `beach line jumps at ${X}`); prevL = l; }
    // the line never runs over land: no OSM island or headland more than 45 m seaward of it
    for (let X = -64 * 896; X < 42 * 896; X += 64) {
      const l = beachLine(X);
      if (!l || l.w === 0) continue;
      const m = seaBinary(X, Math.round(l.y) + 180, 1, 700);
      assert.ok(m.every(Boolean), `OSM land seaward of the beach line at cell column ${(X / 896).toFixed(2)}`);
    }
    for (const c of [[128, 128, 128], [150, 100, 80], [120, 90, 70], [10, 10, 10], [60, 70, 45], [90, 100, 60]]) assert.equal(isShallows(...c), false, `not shallows: ${c}`);
    const drain = (X) => Math.abs(X - (-30 * 896 + 100)) < 5;
    const paint = (i, j) => mk((x, y) => {
      const X = i * 896 - 512 + x, Y = j * 896 - 512 + y, d = Y - (beachLine(X)?.y ?? 0);
      if (d > 40) return (x >> 5) % 2 ? [200, 90, 60] : [90, 150, 60]; // invented houses in the sea
      if (d > -150) return drain(X) ? [60, 120, 130] : d > -120 ? [40, 150, 190] : [235, 195, 120]; // the cell drew sea up to 120 px landward of the line
      return drain(X) ? [60, 70, 60] : [235, 195, 120];
    });
    const jj = Math.floor((beachLine(-30 * 896).y + 448) / 896), ids = [[-30, jj - 1], [-30, jj], [-29, jj]];
    const go = (order) => {
      const cv = new Canvas();
      for (const [i, j] of ids) placeTile(cv, i, j, paint(i, j), { tone: false });
      const classes = new Map(ids.map(([i, j]) => [g.cellId(i, j), classifyCore(cv, i, j)]));
      for (const [i, j] of order) compositeWater(cv, i, j, { classes, cellIdOf });
      return ids.map(([i, j]) => Buffer.from(readCore(cv, i, j)));
    };
    const r1 = go(ids), r2 = go([...ids].reverse());
    assert.ok(r1.every((b, k) => Buffer.compare(b, r2[k]) === 0), "beach line does not depend on cell order");
    let sea = 0, seaN = 0, sandN = 0, sandOk = 0, kept = 0, keptN = 0;
    for (const [k, cj] of [[0, jj - 1], [1, jj]]) for (let y = 0; y < 896; y += 3) for (let x = 100; x < 800; x += 3) {
      const X = -30 * 896 - 448 + x, Y = cj * 896 - 448 + y, d = Y - beachLine(X).y, p = (y * 896 + x) * 3, [r, gg, b] = [r1[k][p], r1[k][p + 1], r1[k][p + 2]];
      if (d > 30 && d < 350) { seaN++; if (isWater(r, gg, b) || !isForeign(r, gg, b)) sea++; }
      if (d < -20 && d > -100 && Math.abs(X - (-30 * 896 + 100)) > 80) { sandN++; if (isBeach(r, gg, b)) sandOk++; }
      if (drain(X) && d < -190 && d > -400 && Math.abs(X - (-30 * 896 + 100)) < 4) { keptN++; if (Math.abs(r - 60) < 12 && Math.abs(gg - 70) < 12) kept++; }
    }
    assert.ok(seaN > 1000 && sea === seaN, `seaward of the line is sea: ${sea}/${seaN}`);
    assert.ok(sandN > 1000 && sandOk > 0.99 * sandN, `landward gap is sand: ${sandOk}/${sandN}`);
    assert.ok(keptN > 20 && kept === keptN, `drain kept: ${kept}/${keptN}`);
    // sand zones: a sea pocket on the beach becomes sand, a stream mouth stays a channel
    {
      const { sandZone } = await import("./beach.mjs");
      const { isLeaf } = await import("./water.mjs");
      assert.ok(isLeaf(70, 140, 45) && isLeaf(40, 95, 25)); assert.ok(!isLeaf(60, 140, 95) && !isLeaf(50, 120, 75) && !isLeaf(40, 150, 190));
      // plants and the road bank inside a full zone stay
      {
        const ci = -49, cj = Math.floor((beachLine(ci * 896).y - 250 + 448) / 896), v = new Canvas();
        placeTile(v, ci, cj, mk(() => [70, 140, 45]), { tone: false });
        compositeWater(v, ci, cj, { classes: new Map([[g.cellId(ci, cj), classifyCore(v, ci, cj)]]), cellIdOf });
        const b = readCore(v, ci, cj);
        let n = 0, kept = 0;
        for (let y = 60; y < 836; y += 4) for (let x = 60; x < 836; x += 4) { const d = cj * 896 - 448 + y - beachLine(ci * 896 - 448 + x).y, p = (y * 896 + x) * 3; if (d < -250 && d > -380) { n++; if (Math.abs(b[p] - 70) < 8 && Math.abs(b[p + 1] - 140) < 8) kept++; } }
        assert.ok(n > 500 && kept === n, `plants kept in a full zone: ${kept}/${n}`);
      }
      for (let d = -400; d < 0; d += 20) { let q = null; for (let X = -50 * 896; X < -27 * 896; X += 2) { const z = sandZone(X, 0, d), v = z ? z.w : 0; if (q !== null) assert.ok(Math.abs(v - q) < 0.05, `sand zone steps at ${X / 896}, d ${d}`); q = v; } }
      for (let X = -29.3 * 896; X < -27.5 * 896; X += 8) assert.ok(sandZone(X, 0, -40).w > 0.6, `zones overlap at ${X / 896}`);
      const ci = -47, cj2 = Math.floor((beachLine(ci * 896).y - 120 + 448) / 896), cv = new Canvas();
      placeTile(cv, ci, cj2, mk(() => [40, 150, 190]), { tone: false });
      const classes = new Map([[g.cellId(ci, cj2), classifyCore(cv, ci, cj2)]]);
      compositeWater(cv, ci, cj2, { classes, cellIdOf });
      const px2 = readCore(cv, ci, cj2);
      let n = 0, sandy = 0, sn = 0, wetN = 0;
      for (let y = 0; y < 896; y += 3) for (let x = 0; x < 896; x += 3) {
        const X = ci * 896 - 448 + x, Y = cj2 * 896 - 448 + y, d = Y - beachLine(X).y, z = sandZone(X, Y, d), p = (y * 896 + x) * 3;
        if (d > -30 || d < -150 || !z) continue;
        if (z.stream === 0) { n++; if (isBeach(px2[p], px2[p + 1], px2[p + 2])) sandy++; }
        if (z.stream === 1) sn++;
        if (z.stream === 1 && isWater(px2[p], px2[p + 1], px2[p + 2])) wetN++;
      }
      assert.ok(n > 1000 && sandy > 0.99 * n, `pocket is sand: ${sandy}/${n}`);
      assert.ok(sn > 50 && wetN > 0.9 * sn, `stream mouth stays: ${wetN}/${sn}`);
    }
    // open sea and composite draw the same waves: one wave origin, also next to the line
    const { drawSeaRegion, waterColour } = await import("./sea.mjs");
    const { swellOrigin } = await import("./beach.mjs");
    const lx = -30 * 896, ly = Math.round(beachLine(lx).y), reg = drawSeaRegion(lx, ly + 60, 40, 40);
    assert.ok(Math.abs(swellOrigin(lx, ly) - beachLine(lx).y) < 1, "waves follow the line at the shore");
    for (let y = 0; y < 40; y++) for (let x = 0; x < 40; x++) {
      const c = waterColour(lx + x, ly + 60 + y, { coastY: swellOrigin(lx + x, ly + 60 + y) });
      for (let q = 0; q < 3; q++) assert.ok(Math.abs(c[q] - reg[(y * 40 + x) * 3 + q]) <= 1, "open sea = composite sea");
    }
    console.log("beach line: OK");
  }
  // a black blotch on land is flagged as dark
  const blot = Uint8Array.from(raw57);
  for (let y = 100; y < 300; y++) for (let x = 100; x < 300; x++) blot.fill(8, (y * 896 + x) * 3, (y * 896 + x) * 3 + 3);
  assert.ok(auditCore(-57, 4, blot, osm).reasons.includes("dark"), "black blotch flagged");
  console.log(`osm water: composite order-independent, ${wet} offshore samples water, land kept; audit land offshore ${before.metrics.land_offshore} -> ${after.metrics.land_offshore}`);
}
// Base layer and complete open sea (#137)
{
  const { baseRect, baseOrder, baseCamera, baseCoreCanvas, BASE_SPAN_PX, parseBaseId } = await import("./base.mjs");
  const r = baseRect();
  assert.deepEqual([r.i0, r.i1, r.j0, r.j1, r.ox, r.oy, r.cols, r.rows], [-64, 41, -17, 4, -57792, -15680, 14, 3]);
  const bo = baseOrder(r);
  assert.equal(bo.length, 42);
  assert.equal(bo[0].id, "b8_2", "order starts at the base cell holding the seed");
  assert.deepEqual(parseBaseId("b13_2"), [13, 2]);
  // the core of b8_2 holds cell (0, 0); its camera is the grid camera at the core centre, 2048 m wide
  const c = baseCoreCanvas(8, 2, r);
  assert.ok(c.x0 <= -448 && c.x1 >= 448 && c.y0 <= -448 && c.y1 >= 448 && c.x1 - c.x0 === BASE_SPAN_PX);
  const bc = baseCamera(8, 2, r), cc = g.cameraAtPx((c.x0 + c.x1) / 2, (c.y0 + c.y1) / 2);
  assert.equal(bc.frustumWidthM, 2048);
  assert.ok(bc.position.every((v, k) => Math.abs(v - cc.position[k]) < 1e-6) && bc.direction.every((v, k) => v === cam.direction[k]));
  assert.ok(g.cellCamera(3, -2).position.every((v, k) => Math.abs(v - g.cameraAtPx(3 * 896, -2 * 896).position[k]) < 1e-9));
  // the plan covers the whole rectangle (#176: area "outer" holds every cell no other area
  // has), so every open-sea cell is a planned cell and none is left to the base layer
  const { SEA } = await import("./sea.mjs");
  const planned = new Set(order.map((o) => o.id));
  const [ri, rj] = [SEA.rect.i, SEA.rect.j];
  assert.equal(planned.size, (ri[1] - ri[0] + 1) * (rj[1] - rj[0] + 1), "every rectangle cell is planned");
  const extra = SEA.cells.filter((e) => e.area === "outer");
  assert.ok(extra.length > 100 && SEA.cells.every((e) => planned.has(e.id)), `${extra.length} outer open-sea cells`);
  // worker pool = drawSeaRegion (custom tint and offsetSampler tint)
  const { seaRegions } = await import("./seapool.mjs");
  const { drawSeaRegion } = await import("./sea.mjs");
  const { offsetSampler } = await import("./water.mjs");
  const tint = () => [4, -3, 6];
  const ref = drawSeaRegion(-30000, 3500, 40, 30, { tint });
  const [pr] = await seaRegions([{ X0: -30000, Y0: 3500, w: 40, h: 30 }], 2);
  let md = 0;
  for (let q = 0; q < 1200; q++) for (let k = 0; k < 3; k++) md = Math.max(md, Math.abs(Math.max(0, Math.min(255, Math.round(pr.rgb[q * 3 + k] + tint()[k] * pr.keep[q]))) - ref[q * 3 + k]));
  assert.equal(md, 0, "worker sea matches drawSeaRegion");
  const stSampler = offsetSampler({ S: 64, gx0: -500, gy0: 40, GW: 16, GH: 16, fields: [0, 1, 2].map((c) => Float64Array.from({ length: 256 }, (_, k) => (c - 1) * 3 + (k % 5))) });
  const refS = drawSeaRegion(-30000, 3500, 40, 30, { tint: stSampler });
  let mdS = 0;
  for (let y = 0; y < 30; y++) for (let x = 0; x < 40; x++) {
    const q = y * 40 + x, tv = stSampler(-30000 + x, 3500 + y);
    for (let k = 0; k < 3; k++) mdS = Math.max(mdS, Math.abs(Math.max(0, Math.min(255, Math.round(pr.rgb[q * 3 + k] + tv[k] * pr.keep[q]))) - refS[q * 3 + k]));
  }
  assert.equal(mdS, 0, "worker sea + offsetSampler tint matches drawSeaRegion");
  console.log(`base: 42 frames of 8 x 8 cells from b8_2; open sea: ${extra.length} outer cells; worker pool exact`);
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
  const { rerollMax, loadRerollApprovals } = await import("./coverage.mjs");
  const ap = [{ cell: "a", phase: 6, extra: 1 }, { cell: "a", phase: 2, extra: 2 }, { cell: "b", phase: 6, extra: -4 }];
  assert.equal(rerollMax(ap, "a", 6), 4); assert.equal(rerollMax(ap, "a", 2), 5);
  assert.equal(rerollMax(ap, "b", 6), 3); assert.equal(rerollMax(ap, "c", 6), 3); assert.equal(rerollMax(undefined, "a", 6), 3);
  // the committed approvals parse and name real cells
  const committed = loadRerollApprovals();
  const ids = new Set(buildOrder(loadCells()).map((c) => c.id));
  for (const a of committed) { assert.ok(ids.has(a.cell), a.cell); assert.ok(Number.isInteger(a.phase) && a.extra >= 1 && a.approved && a.issue, JSON.stringify(a)); }
  console.log("qa: candidate names and re-roll counts OK");
}
{
  // neighbour context (#126): neighbours' overlap strips land where they overlap, grey elsewhere
  const { neighbourContext, overlapRect } = await import("./seams.mjs");
  const W = g.FRAME_PX, C = g.CELL_PX, fill = (v) => Buffer.alloc(W * W * 3, v);
  const ctx = neighbourContext([{ di: 1, dj: 0, px: fill(200) }, { di: 0, dj: -1, px: fill(50) }]);
  const at = (x, y) => ctx[(y * W + x) * 3];
  const r = overlapRect(1, 0);
  assert.equal(r.x0, C); assert.equal(at(W - 1, W / 2), 200); assert.equal(at(W / 2, 0), 50);
  assert.equal(at(W / 2, W / 2), 128); assert.equal(at(C - 1, W / 2), 128);
  console.log("seams: neighbour context OK");
  // a corner whose content differs (dark tree against bright roof) does not fit a wild tone (#149)
  const { MAX_TONE_SHIFT, MIN_TONE_GAIN } = await import("./seams.mjs");
  const noisy = (m, k) => { const b = Buffer.alloc(W * W * 3); for (let p = 0; p < b.length; p++) b[p] = m + ((p * 7919) % 13 - 6) * k; return b; };
  const wild = toneMatch(noisy(40, 1), [{ di: -1, dj: 1, px: noisy(200, 4) }]).corrections[0];
  for (let c2 = 0; c2 < 3; c2++) {
    assert.ok(wild.gain[c2] <= 1 / MIN_TONE_GAIN + 0.01 && wild.gain[c2] >= MIN_TONE_GAIN - 0.01, "tone gain bounded");
    assert.ok(Math.abs(wild.gain[c2] * 40 + wild.offset[c2] - 40) <= MAX_TONE_SHIFT + 1, "tone shift bounded");
  }
  // equal contrast gives gain 1 in both directions, and a side overlap is matched fully
  for (const [m1, m2] of [[40, 200], [200, 40]]) {
    const cr = toneMatch(noisy(m1, 1), [{ di: -1, dj: 1, px: noisy(m2, 1) }]).corrections[0];
    for (let c2 = 0; c2 < 3; c2++) assert.ok(Math.abs(cr.gain[c2] - 1) < 0.05, `corner gain ${cr.gain[c2]} for equal contrast`);
  }
  const side = toneMatch(noisy(150, 1), [{ di: -1, dj: 0, px: noisy(100, 1) }]).corrections[0];
  assert.ok(Math.abs(side.gain[0] * 150 + side.offset[0] - 100) < 2, "side overlap matched fully");
  // tone-v2 (#282): surrounded dark forest frame does not form a dark bullseye at (512, 512)
  const darkForest = Buffer.alloc(W * W * 3);
  const brightForest = Buffer.alloc(W * W * 3);
  for (let p = 0; p < W * W; p++) {
    darkForest[p * 3] = 51; darkForest[p * 3 + 1] = 75; darkForest[p * 3 + 2] = 52;
    brightForest[p * 3] = 65; brightForest[p * 3 + 1] = 130; brightForest[p * 3 + 2] = 58;
  }
  const fourSides = [[-1, 0], [1, 0], [0, -1], [0, 1]].map(([di, dj]) => ({ di, dj, px: brightForest }));
  const matched = toneMatch(darkForest, fourSides).px;
  const edgeG = matched[(512 * W + 32) * 3 + 1];
  const centerG = matched[(512 * W + 512) * 3 + 1];
  assert.ok(Math.abs(centerG - edgeG) <= 2 && Math.abs(centerG - 130) <= 2, `no center bullseye: edgeG=${edgeG} centerG=${centerG}`);
}
{
  // a contact sheet taller than a JPEG allows is cut into pages at row starts
  const { sheetPages } = await import("./qa.mjs");
  assert.deepEqual(sheetPages([], 500, 1000), [{ top: 0, bottom: 500 }]);
  const rows = Array.from({ length: 30 }, (_, k) => 40 + k * 100);
  const pages = sheetPages(rows, 3040, 1000);
  assert.equal(pages[0].top, 0); assert.equal(pages.at(-1).bottom, 3040);
  for (let n = 1; n < pages.length; n++) { assert.equal(pages[n].top, pages[n - 1].bottom); assert.ok(rows.includes(pages[n].top)); }
  assert.ok(pages.every((q) => q.bottom - q.top <= 1000));
  assert.throws(() => sheetPages([], 2000, 1000));
  console.log("qa: contact sheet pages OK");
}
{
  // even green tone (#126): a lighter green cell moves toward its neighbours, with no step at the
  // shared edge; water and roofs are untouched; a lone cell does not change
  const { green, greenStats, toneShifts, applyShifts } = await import("./eventone.mjs");
  const C = g.CELL_PX, core = (r, gg, b) => { const o = Buffer.alloc(C * C * 3); for (let p = 0; p < C * C; p++) { o[p * 3] = r; o[p * 3 + 1] = gg; o[p * 3 + 2] = b; } return o; };
  assert.equal(green(40, 150, 190), 0); assert.equal(green(190, 90, 60), 0); assert.equal(green(40, 130, 40), 1);
  const cells = [];
  for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) { const px = i || j ? core(40, 120, 40) : core(60, 140, 60); cells.push({ i, j, px, ...greenStats(px) }); }
  const sh = toneShifts(cells), at = (i, j) => cells.find((c) => c.i === i && c.j === j);
  const mid = applyShifts(at(0, 0).px, 0, 0, sh), east = applyShifts(at(1, 0).px, 1, 0, sh);
  const px = (b, x, y) => b[(y * C + x) * 3 + 1];
  const d0 = px(mid, C / 2, C / 2) - 140;
  assert.ok(d0 < -5 && d0 > -20, `lighter cell darkened by ${d0}`);
  assert.ok(Math.abs((px(mid, C - 1, C / 2) - 140) - (px(east, 0, C / 2) - 120)) <= 1, "the shift is continuous across the edge");
  assert.equal(Buffer.compare(applyShifts(core(40, 150, 190), 0, 0, sh), core(40, 150, 190)), 0, "water kept");
  assert.equal([...toneShifts([cells[0]]).values()].flat().some((v) => v !== 0), false, "alone: no shift");
  // a change of one cell does not reach cells more than 3 away, and tiny changes are rounded off
  const row = (v) => toneShifts(Array.from({ length: 12 }, (_, i) => ({ i, j: 0, share: 1, mean: [40, 120 + (i === 0 ? v : (i * 7) % 5), 40] })));
  const a = row(0), b = row(10), k = (m, i) => JSON.stringify(m.get(`${i},0`) ?? null);
  for (let i = 4; i < 12; i++) assert.equal(k(a, i), k(b, i), `cell ${i} unchanged`);
  const { EVEN_TONE, evenTone } = await import("./eventone.mjs");
  assert.ok(EVEN_TONE); process.env.EVEN_TONE = "0";
  assert.equal(evenTone(cells, (c) => c.px).size, 0, "EVEN_TONE=0 turns it off");
  delete process.env.EVEN_TONE;
  assert.ok(evenTone(cells, (c) => c.px).size > 0);
  // no jump at the green threshold
  const edge = (share) => toneShifts([{ i: 0, j: 0, share, mean: [40, 150, 40] }, { i: 1, j: 0, share: 1, mean: [40, 120, 40] }]).get("0,0")?.[1] ?? 0;
  for (let q = 0.35; q < 0.75; q += 0.01) assert.ok(Math.abs(edge(q + 0.01) - edge(q)) <= 2, "smooth in the green share");
  console.log("even tone: OK");
}
// Tide shoreline alignment (#231): bounds, smooth clamp steps, and eastern seaward alignment
{
  const { decode, eastShoreShiftM } = await import("./build_shore.mjs");
  const shoreLines = decode(fs.readFileSync("../crates/viewer/data/shore.bin"));
  assert.ok(shoreLines.length >= 3, "shore.bin has expected beach lines");
  for (const l of shoreLines) {
    for (let k = 0; k < l.length; k++) {
      const p = l[k];
      assert.ok(p.x >= 0 && p.x <= 94976 && p.y >= 0 && p.y <= 19712, `point in rect: ${p.x},${p.y}`);
      assert.ok(p.clamp >= 0 && p.clamp <= 40, `clamp in range: ${p.clamp}`);
      if (k > 0) assert.ok(Math.abs(p.clamp - l[k - 1].clamp) < 2.5, `clamp step too large: ${Math.abs(p.clamp - l[k - 1].clamp)}`);
    }
  }
  assert.ok(eastShoreShiftM(3) < -25, `col 3 shifts seaward (${eastShoreShiftM(3)})`);
  assert.equal(eastShoreShiftM(-5), 0, "southwest beaches untouched by east shift");
  console.log("shore alignment: OK");
}
// Ship water mask (#57): water.bin matches osmwater.mjs (sea + river polygons, land & islands excluded)
{
  const { decode } = await import("./build_water.mjs");
  const { seaBinary, riverBinary } = await import("./osmwater.mjs");
  const w = decode(fs.readFileSync("../crates/viewer/data/water.bin"));
  assert.ok(w.coast.length >= 10 && w.river.length >= 5, "water.bin has coast and river");
  const hasWater = (x, y) => {
    let sea = true;
    for (const poly of w.coast) {
      for (let k = 0; k + 1 < poly.length; k++) {
        const [ax, ay] = poly[k], [bx, by] = poly[k + 1];
        if ((ax > x) !== (bx > x) && ay + ((x - ax) * (by - ay)) / (bx - ax) > y) sea = !sea;
      }
    }
    if (sea) return true;
    let riv = false;
    for (const r of w.river) {
      for (let k = 0; k + 1 < r.length; k++) {
        const [ax, ay] = r[k], [bx, by] = r[k + 1];
        if ((ay > y) !== (by > y) && x < ax + ((y - ay) * (bx - ax)) / (by - ay)) riv = !riv;
      }
    }
    return riv;
  };
  for (const [cx, cy, want, label] of [
    [0, 0, false, "Matriz on land"],
    [-3880, 2450, false, "Ilha das Cabras on land"],
    [2 * 896, 2 * 896, true, "open sea"],
    [-2800, -4500, true, "Rio Itanhaém estuary"],
  ]) {
    const osm = Boolean(seaBinary(cx, cy, 1, 1)[0] || riverBinary(cx, cy, 1)[0]);
    assert.equal(osm, want, `${label} osmwater`);
    assert.equal(hasWater(cx + 0.5, cy + 0.5), want, `${label} water.bin`);
  }
  console.log("water mask: OK");
}
// Depth pass (#68): orthographic depth comparison D_surface < D_sprite <=> z_surface > z_sprite + pixel encoding
{
  const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const tilt = (45 * Math.PI) / 180;
  const heading = (330 * Math.PI) / 180;
  const dirEnu = [Math.sin(heading) * Math.cos(tilt), Math.cos(heading) * Math.cos(tilt), -Math.sin(tilt)];
  for (const [X, Y] of [[0, 0], [-348.27, -331.72], [-2010.37, -478.24]]) {
    const camPos = g.cameraAtPx(X / g.MPP, -Y / g.MPP, g.FRAME_PX * g.MPP, 3000).position;
    const camEnu = g.ecefToEnu(camPos);
    const pointEnu = (u) => {
      const d = (Y * Math.cos(tilt) - u) / Math.sin(tilt);
      return [0, 1, 2].map((k) => X * g.RIGHT[k] + Y * g.UP[k] + d * dirEnu[k]);
    };
    const roof = pointEnu(15.0), car = pointEnu(3.0);
    const depthOf = (p) => dot([p[0] - camEnu[0], p[1] - camEnu[1], p[2] - camEnu[2]], dirEnu);
    assert.ok(Math.abs(roof[2] - 15.0) < 1e-6 && Math.abs(car[2] - 3.0) < 1e-6);
    assert.ok(depthOf(roof) < depthOf(car), "surface roof is closer along DIR iff z_surface > z_sprite");
    const q = Math.max(1, Math.min(4095, Math.round((roof[2] + 32.0) / 0.25) + 1));
    const decoded = -32.0 + ((((q >> 8) << 8) | (q & 0xff)) - 1) * 0.25;
    assert.ok(Math.abs(decoded - 15.0) <= 0.125);
  }
  console.log("depth math: OK");
}
// Beach areas (#67): OSM natural=beach projection, clipping, simplification, and beach_areas.bin
{
  const { decode: decodeBeaches, encode: encodeBeaches, clipRect, simplifyClosed, joinWays, ringArea } = await import("./build_beaches.mjs");
  const rawBeaches = fs.readFileSync("../crates/viewer/data/beach_areas.bin");
  assert.ok(rawBeaches.length < 30_000, `beach_areas.bin compact (${rawBeaches.length} B)`);
  const beaches = decodeBeaches(rawBeaches);
  assert.ok(beaches.length >= 6, `expected beaches, got ${beaches.length}`);
  assert.ok(beaches.some((b) => b.name === "Praia do Sonho"), "Praia do Sonho present");
  assert.ok(beaches.some((b) => b.name === "Praia Cibratel"), "Praia Cibratel present");
  assert.ok(beaches.some((b) => b.bbox[0] <= 57792 && b.bbox[2] >= 57792), "Centro beach covers Matriz longitude");
  for (const b of beaches) {
    assert.ok(b.outer.length >= 3 && b.area > 0, `${b.name}: invalid geometry`);
    assert.ok(b.bbox[0] >= 0 && b.bbox[2] <= 94976 && b.bbox[1] >= 0 && b.bbox[3] <= 19712, `bbox in rect: ${b.bbox}`);
    for (const [x, y] of b.outer) assert.ok(x >= -0.01 && x <= 94976.01 && y >= -0.01 && y <= 19712.01, `vertex in rect: ${x},${y}`);
  }
  assert.deepEqual(encodeBeaches(beaches), rawBeaches, "beach_areas.bin round-trips identically");
  const joined = joinWays([[[0, 0], [10, 0]], [[10, 10], [10, 0]], [[10, 10], [0, 10], [0, 0]]]);
  assert.equal(joined.length, 1);
  assert.equal(joined[0].length, 5);
  const clipped = clipRect([[-10, 2], [20, 2], [20, 8], [-10, 8]], [0, 0, 10, 10]);
  assert.equal(ringArea(clipped), 60);
  const simp = simplifyClosed([[0, 0], [5, 0.1], [10, 0], [10, 10], [0, 10]], 1.0);
  assert.equal(simp.length, 4);
  console.log("beach areas: OK");
}
// Photo audit (#149): synthetic cases, satellite reprojection, budget, mock end to end
await import("./test-photo-audit.mjs");
