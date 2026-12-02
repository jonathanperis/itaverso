// Free self-test of the incremental stitch (#125; no network, no keys). Separate from
// test.mjs because it stitches a small block six times (about a minute): pipeline CI runs
// both, the paid workflow's self-test only test.mjs.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import sharp from "sharp";
import * as g from "./grid.mjs";
import { readCore, stitchAll, tintDelta } from "./stitch.mjs";
import { evenTone, applyShifts } from "./eventone.mjs";
import { StepCache } from "./stitchcache.mjs";
import { offsetSampler } from "./water.mjs";

const W = 1024;
const mk = (f) => { const b = Buffer.alloc(W * W * 3); for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) { const k = (y * W + x) * 3; const v = f(x, y); b[k] = v[0]; b[k + 1] = v[1]; b[k + 2] = v[2]; } return b; };
const world = (X, Y) => [120 + 60 * Math.sin(X / 37), 140 + 50 * Math.cos(Y / 23), 100 + 40 * Math.sin((X + Y) / 51)];

// Incremental stitch (#125): a synthetic coast block (model cells, OSM water composite and a
// blended open-sea cell), stitched in full, again from the cache, and after one cell changes;
// the incremental result must equal a fresh full stitch byte for byte (tint tolerance 0), and
// stay within 1 level with a tint tolerance.
{
  // tint fields: the difference is bounded over the bins a region samples
  const st = (v) => ({ S: 64, gx0: 0, gy0: 0, GW: 10, GH: 10, fields: [0, 1, 2].map(() => Float64Array.from({ length: 100 }, (_, k) => (k === 99 ? v : 0))) });
  assert.equal(tintDelta(offsetSampler(st(0)), offsetSampler(st(3)), 0, 0, 128, 128), 0, "far bins do not count");
  assert.equal(tintDelta(offsetSampler(st(0)), offsetSampler(st(3)), 500, 500, 128, 128), 3);
  assert.equal(tintDelta(null, offsetSampler(st(0)), 0, 0, 1, 1), Infinity);
  const frame = (i, j, cast) => mk((x, y) => {
    const X = i * 896 - 512 + x, Y = j * 896 - 512 + y;
    if (Y > j * 896 + 200) return [40 + cast, 150, 190 - cast]; // water in the south of each frame
    return world(X, Y).map((v, c) => Math.max(0, Math.min(255, v + (c ? 0 : cast))));
  });
  const casts = { "-59,3": 4, "-58,3": -6, "-57,3": 10, "-59,4": 0, "-58,4": 7, "-57,4": -3 };
  const png = (raw) => sharp(raw, { raw: { width: W, height: W, channels: 3 } }).png().toBuffer();
  const mkCells = async (over = {}) => [
    ...await Promise.all(Object.entries(casts).map(async ([k, v]) => { const [i, j] = k.split(",").map(Number); return { id: g.cellId(i, j), i, j, buf: await png(frame(i, j, over[k] ?? v)), sea: false }; })),
    { id: g.cellId(-58, 5), i: -58, j: 5, buf: null, sea: true },
  ];
  const cores = (r, cs) => new Map(cs.map((c) => [c.id, readCore(r.canvas, c.i, c.j)]));
  const same = (a, b) => [...a.keys()].filter((k) => Buffer.compare(Buffer.from(a.get(k)), Buffer.from(b.get(k))) !== 0);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "stitch-cache-"));
  try {
    const t0 = Date.now();
    const cs = await mkCells();
    const full = await stitchAll(cs, { cache: new StepCache(dir, { read: false }) });
    const again = await stitchAll(cs, { cache: new StepCache(dir) });
    assert.equal(again.placed, 0, "nothing restitched when nothing changed");
    assert.deepEqual([again.stats.water[1], again.stats.blend[1]], [0, 0], "no composite or sea redrawn when nothing changed");
    assert.deepEqual(same(cores(full, cs), cores(again, cs)), [], "cached stitch = full stitch");
    // the same frames give the same keys; a changed frame changes its own key and those of
    // the neighbours placed after it, never of the ones placed before it
    assert.equal(full.meta["x-59_y3"].inputs.place, again.meta["x-59_y3"].inputs.place);
    const cs2 = await mkCells({ "-58,4": 25 });
    const inc = await stitchAll(cs2, { cache: new StepCache(dir) });
    const fresh = await stitchAll(cs2, { cache: new StepCache(null) });
    assert.ok(inc.placed >= 1 && inc.placed < 6, `incremental placed ${inc.placed} of 6`);
    for (const id of ["x-59_y3", "x-58_y3", "x-57_y3", "x-59_y4"]) assert.equal(inc.meta[id].inputs.place, full.meta[id].inputs.place, `${id} placed before the change keeps its key`);
    assert.notEqual(inc.meta["x-58_y4"].inputs.place, full.meta["x-58_y4"].inputs.place);
    assert.deepEqual(same(cores(inc, cs2), cores(fresh, cs2)), [], "incremental stitch = fresh full stitch, byte for byte");
    assert.deepEqual(JSON.parse(JSON.stringify(inc.meta)), JSON.parse(JSON.stringify(fresh.meta)), "same index metadata");
    // the even green tone on top gives the same cores for both
    const finalCores = (r, cc) => { const sh = evenTone(cc, (c) => readCore(r.canvas, c.i, c.j)); return new Map(cc.map((c) => [c.id, applyShifts(readCore(r.canvas, c.i, c.j), c.i, c.j, sh)])); };
    assert.deepEqual(same(finalCores(inc, cs2), finalCores(fresh, cs2)), [], "even tone: incremental = full");
    // with a tint tolerance, reused water and sea stay within 1 level of a full stitch
    const cs3 = await mkCells({ "-58,4": 25, "-57,4": -9 });
    const tol = await stitchAll(cs3, { cache: new StepCache(dir), tintEps: 0.5 });
    const ref = await stitchAll(cs3, { cache: new StepCache(null) });
    let md = 0;
    for (const [k, a] of cores(tol, cs3)) { const b = cores(ref, cs3).get(k); for (let q = 0; q < a.length; q++) md = Math.max(md, Math.abs(a[q] - b[q])); }
    assert.ok(md <= 1, `tint tolerance: max difference ${md} levels`);
    console.log(`incremental: no change -> 0 of 6 restitched; one cell changed -> ${inc.placed} of 6 restitched, ${inc.stats.water[1]} of ${inc.stats.water[0] + inc.stats.water[1]} composites, byte-identical to a full stitch; tint tolerance 0.5 -> max ${md} level (${((Date.now() - t0) / 1000).toFixed(0)} s)`);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
}
