// Seam stitcher (#35): turns stored stylized frames (1024 px, 128 px overlap) into the
// canonical seam-resolved output, one 896 x 896 core image per cell, which tile the
// canvas with no overlap (format: docs/stitched-tiles.md). Stylized pixels only; no
// paid calls; deterministic for a given set of tiles.
//
// Tiles are placed one by one in tile order (order.mjs) on a sparse canvas. For each:
//  1. tone match: a low-frequency gain/offset field fitted on the overlap with what is
//     already on the canvas (32 px blocks, smoothed over 96 px), interpolated across the
//     frame and faded out with distance from the overlap;
//  2. seam: on every side that overlaps the canvas, a minimum-cost path through the
//     128 px overlap, by dynamic programming on colour + gradient difference summed
//     over the feather window;
//  3. feather: 14 px on each side of the path (FEATHER_PX); where the canvas itself ends
//     inside the frame, its weight also ramps to zero over 28 px.
// Open-sea cells (sea.mjs) go last and are not tone-matched one by one: they are drawn
// with one shared tint field fitted to the water of the model-drawn cells around them,
// so the sea has no per-cell tone steps.
// Last, the mean green of neighbouring green cells is evened (#126, eventone.mjs; EVEN_TONE=0
// turns it off).
//
// Incremental (#125, stitchcache.mjs): every step (placing a frame, compositing the OSM
// water of a core, drawing an open-sea cell, fitting the tint fields) is keyed by a hash of
// all its inputs and kept in a step cache; a step whose key is cached is not recomputed.
// Cores whose pixels did not change are not re-encoded, previews only when one of their
// cores changed. The result is the full stitch's, byte for byte, except that reused water
// and open-sea results may have been drawn with tint fields up to TINT_EPS levels away from
// this run's (at most 1 level per pixel; STITCH_TINT_EPS=0 makes it exact).
//
//   node stitch.mjs            reads TILES_DIR/tiles (coverage.json + tiles), writes
//                              TILES_DIR/tiles/stitched/ and the previews
//   env STITCH_CACHE           step cache directory (default TILES_DIR/../stitch-cache; off = none)
//   env FULL_STITCH=1          ignore the cache and the stored cores (and refill the cache)
//   env STITCH_TINT_EPS        tint tolerance for reused water / open sea (default TINT_EPS)
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX, FRAME_PX, FEATHER_PX, cellId } from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { baseOrder, baseRect, BASE_STEP, BASE_MPP } from "./base.mjs";
import { createWorkerPool, defaultThreads, seaRegions } from "./seapool.mjs";
import { SEA, SEA_IDS, SEA_MODEL, drawSea, drawSeaRegion } from "./sea.mjs";
import { RIVER_IDS, RIVER_RECOLOUR, recolourRiver } from "./river.mjs";
import { OSM_WATER_MODEL, SEA_CELL_SHARE, LINE_R, isWater, isSurf, classifyCore, isCellWet, WATER_MARGIN, buildCompositeClasses, extractCompositeCoreRgb, compositeWater, tintFieldGrid, solveOffsetField, extentOf, cellWater, cellSeaShare, fitWaterTints, offsetSampler } from "./water.mjs";
import { EVEN_TONE, evenTone, applyShifts } from "./eventone.mjs";
import { BEACH_MODEL } from "./beach.mjs";
import { StepCache, stitchCodeHash, sha256 } from "./stitchcache.mjs";

export const STITCH_VERSION = "stitch-v2";
const W = FRAME_PX, HALF = (FRAME_PX - CELL_PX) / 2, K = FRAME_PX - CELL_PX; // 1024, 64, 128
const F = FEATHER_PX; // 14
const B = 32, NB = W / B; // tone blocks
const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);

// ---------------- sparse canvas (global px, 128 px blocks) ----------------
const CB = 128;
// The whole drawn map does not fit a hosted runner's memory once every cell of the rectangle is
// planned (#176: ~2,300 cells x 896^2 px x 4 B = ~7.5 GB). With a limit (STITCH_CANVAS_MB, or
// `maxMB`), the least recently used blocks are paged out to fixed 64 KiB slots of one temporary
// file and paged back in on use. Paging only moves bytes, so the output is identical.
const SLOT = CB * CB * 4; // rgb (3) + filled mask (1) per px = 65,536 B
export class Canvas {
  constructor({ maxMB = Number(process.env.STITCH_CANVAS_MB) || 0, dir = process.env.RUNNER_TEMP || os.tmpdir() } = {}) {
    this.blocks = new Map(); // key -> block, least recently used first when bounded
    this.maxBlocks = maxMB > 0 ? Math.max(16, Math.floor((maxMB * 2 ** 20) / SLOT)) : 0;
    this.dir = dir;
    this.fd = null;
    this.slots = new Map(); // key -> slot index in the page file
    this.paged = { out: 0, in: 0 };
  }
  _blk(bx, by, create) {
    const key = `${bx},${by}`;
    let b = this.blocks.get(key);
    if (b) {
      if (this.maxBlocks) { this.blocks.delete(key); this.blocks.set(key, b); }
      return b;
    }
    if (this.slots.has(key)) b = this._pageIn(key);
    else if (create) b = { rgb: new Uint8Array(CB * CB * 3), m: new Uint8Array(CB * CB) };
    else return undefined;
    this.blocks.set(key, b);
    this._trim();
    return b;
  }
  _trim() {
    while (this.maxBlocks && this.blocks.size > this.maxBlocks) {
      const [key, b] = this.blocks.entries().next().value;
      this.blocks.delete(key);
      if (this.fd === null) {
        const file = path.join(this.dir, `itaverso-canvas-${process.pid}-${crypto.randomBytes(4).toString("hex")}.bin`);
        const fd = fs.openSync(file, "w+");
        this.file = file;
        this.fd = fd;
        // the exit hook holds only the file, never the canvas: a canvas dropped mid-stitch
        // (CacheError retry) is collected instead of staying pinned next to the new one
        this._onExit = () => { try { fs.closeSync(fd); fs.unlinkSync(file); } catch { /* already gone */ } };
        process.once("exit", this._onExit);
      }
      let slot = this.slots.get(key);
      if (slot === undefined) { slot = this.slots.size; this.slots.set(key, slot); }
      fs.writeSync(this.fd, b.rgb, 0, b.rgb.length, slot * SLOT);
      fs.writeSync(this.fd, b.m, 0, b.m.length, slot * SLOT + b.rgb.length);
      this.paged.out++;
    }
  }
  _pageIn(key) {
    const slot = this.slots.get(key), b = { rgb: new Uint8Array(CB * CB * 3), m: new Uint8Array(CB * CB) };
    fs.readSync(this.fd, b.rgb, 0, b.rgb.length, slot * SLOT);
    fs.readSync(this.fd, b.m, 0, b.m.length, slot * SLOT + b.rgb.length);
    this.paged.in++;
    return b;
  }
  /** Delete the page file (also done at exit). */
  close() {
    if (this.fd === null) return;
    process.removeListener("exit", this._onExit);
    this._onExit();
    this.fd = null;
  }
  /** Copy a w x h region at global (x0, y0): { rgb, filled }. */
  read(x0, y0, w, h) {
    const rgb = new Uint8Array(w * h * 3), filled = new Uint8Array(w * h);
    for (let by = Math.floor(y0 / CB); by * CB < y0 + h; by++) for (let bx = Math.floor(x0 / CB); bx * CB < x0 + w; bx++) {
      const b = this._blk(bx, by, false); if (!b) continue;
      const ya = Math.max(y0, by * CB), yb = Math.min(y0 + h, (by + 1) * CB), xa = Math.max(x0, bx * CB), xb = Math.min(x0 + w, (bx + 1) * CB);
      for (let y = ya; y < yb; y++) {
        const src = (y - by * CB) * CB + (xa - bx * CB), dst = (y - y0) * w + (xa - x0), n = xb - xa;
        filled.set(b.m.subarray(src, src + n), dst);
        rgb.set(b.rgb.subarray(src * 3, (src + n) * 3), dst * 3);
      }
    }
    return { rgb, filled };
  }
  /** Write a w x h region; pixels become filled (only where mask[p], when a mask is given). */
  write(x0, y0, w, h, rgb, mask = null) {
    for (let by = Math.floor(y0 / CB); by * CB < y0 + h; by++) for (let bx = Math.floor(x0 / CB); bx * CB < x0 + w; bx++) {
      const b = this._blk(bx, by, true);
      const ya = Math.max(y0, by * CB), yb = Math.min(y0 + h, (by + 1) * CB), xa = Math.max(x0, bx * CB), xb = Math.min(x0 + w, (bx + 1) * CB);
      for (let y = ya; y < yb; y++) {
        const dst = (y - by * CB) * CB + (xa - bx * CB), src = (y - y0) * w + (xa - x0), n = xb - xa;
        if (!mask) { b.m.fill(1, dst, dst + n); b.rgb.set(rgb.subarray(src * 3, (src + n) * 3), dst * 3); continue; }
        for (let t = 0; t < n; t++) if (mask[src + t]) {
          b.m[dst + t] = 1;
          b.rgb[(dst + t) * 3] = rgb[(src + t) * 3]; b.rgb[(dst + t) * 3 + 1] = rgb[(src + t) * 3 + 1]; b.rgb[(dst + t) * 3 + 2] = rgb[(src + t) * 3 + 2];
        }
      }
    }
  }
}
export const frameOrigin = (i, j) => [i * CELL_PX - W / 2, j * CELL_PX - W / 2];

// ---------------- low-frequency tone match ----------------
/** Fill unknown cells of a NB x NB field by membrane relaxation, then smooth it. */
function fillField(val, known, iters = 300) {
  const v = Float64Array.from(val);
  if (!known.some(Boolean)) return v;
  for (let it = 0; it < iters; it++) {
    for (let y = 0; y < NB; y++) for (let x = 0; x < NB; x++) {
      const k = y * NB + x; if (known[k]) continue;
      let s = 0, n = 0;
      if (x > 0) { s += v[k - 1]; n++; } if (x < NB - 1) { s += v[k + 1]; n++; }
      if (y > 0) { s += v[k - NB]; n++; } if (y < NB - 1) { s += v[k + NB]; n++; }
      v[k] = s / n;
    }
  }
  return blur(v, 2);
}
function blur(v, passes) {
  let a = Float64Array.from(v);
  for (let p = 0; p < passes; p++) {
    const b = new Float64Array(a.length);
    for (let y = 0; y < NB; y++) for (let x = 0; x < NB; x++) {
      let s = 0, n = 0;
      for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
        const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= NB || Y >= NB) continue;
        const w = (dx ? 1 : 2) * (dy ? 1 : 2); s += w * a[Y * NB + X]; n += w;
      }
      b[y * NB + x] = s / n;
    }
    a = b;
  }
  return a;
}
/** Bilinear sample of an NB x NB block-centre field at frame pixel (x, y). */
function sampleField(f, x, y) {
  const u = clamp((x + 0.5) / B - 0.5, 0, NB - 1), v = clamp((y + 0.5) / B - 0.5, 0, NB - 1);
  const x0 = Math.min(NB - 2, Math.floor(u)), y0 = Math.min(NB - 2, Math.floor(v)), fx = u - x0, fy = v - y0;
  const k = y0 * NB + x0;
  return (f[k] * (1 - fx) + f[k + 1] * fx) * (1 - fy) + (f[k + NB] * (1 - fx) + f[k + NB + 1] * fx) * fy;
}

// Exact 1D squared Euclidean distance transform (Felzenszwalb-Huttenlocher), O(n).
const EDT_INF = 1e20;
function edt1d(f, n, d, v, z) {
  let k = -1;
  for (let q = 0; q < n; q++) {
    if (f[q] >= EDT_INF) continue;
    if (k < 0) {
      k = 0; v[0] = q; z[0] = -Infinity; z[1] = Infinity;
      continue;
    }
    let s;
    while (true) {
      const vk = v[k];
      s = ((f[q] + q * q) - (f[vk] + vk * vk)) / (2 * (q - vk));
      if (s > z[k]) break;
      k--;
      if (k < 0) break;
    }
    k++;
    v[k] = q;
    z[k] = k === 0 ? -Infinity : s;
    z[k + 1] = Infinity;
  }
  if (k < 0) {
    for (let q = 0; q < n; q++) d[q] = EDT_INF;
    return;
  }
  let p = 0;
  for (let q = 0; q < n; q++) {
    while (z[p + 1] < q) p++;
    const dx = q - v[p];
    d[q] = dx * dx + f[v[p]];
  }
}

/** Exact 2D Euclidean distance transform on an NB x NB binary mask, scaled by B, O(NB^2). */
function exactDistField(known) {
  const f = new Float64Array(NB), d = new Float64Array(NB);
  const v = new Int32Array(NB), z = new Float64Array(NB + 1);
  const tmp = new Float64Array(NB * NB), dist = new Float64Array(NB * NB);
  for (let x = 0; x < NB; x++) {
    for (let y = 0; y < NB; y++) f[y] = known[y * NB + x] ? 0 : EDT_INF;
    edt1d(f, NB, d, v, z);
    for (let y = 0; y < NB; y++) tmp[y * NB + x] = d[y];
  }
  for (let y = 0; y < NB; y++) {
    const row = y * NB;
    for (let x = 0; x < NB; x++) f[x] = tmp[row + x];
    edt1d(f, NB, d, v, z);
    for (let x = 0; x < NB; x++) dist[row + x] = d[x] >= EDT_INF ? Infinity : Math.sqrt(d[x]) * B;
  }
  return dist;
}

/**
 * Tone-match frame `px` to canvas pixels `c` where `filled`. Returns { px, stats }.
 * gain is clamped to [0.85, 1.18]; the correction fades out by a cosine over FALL_PX
 * from the nearest overlap block.
 */
export function toneMatchField(px, c, filled, { FALL_PX = 768 } = {}) {
  const NB2 = NB * NB;
  const known = new Uint8Array(NB2);
  const sn = new Int32Array(NB2);
  const sa0 = new Float64Array(NB2), sa1 = new Float64Array(NB2), sa2 = new Float64Array(NB2);
  const saa0 = new Float64Array(NB2), saa1 = new Float64Array(NB2), saa2 = new Float64Array(NB2);
  const sb0 = new Float64Array(NB2), sb1 = new Float64Array(NB2), sb2 = new Float64Array(NB2);
  const sbb0 = new Float64Array(NB2), sbb1 = new Float64Array(NB2), sbb2 = new Float64Array(NB2);
  let knownCount = 0;
  for (let by = 0; by < NB; by++) for (let bx = 0; bx < NB; bx++) {
    const bk = by * NB + bx;
    let n = 0, a0 = 0, a1 = 0, a2 = 0, aa0 = 0, aa1 = 0, aa2 = 0;
    let b0 = 0, b1 = 0, b2 = 0, bb0 = 0, bb1 = 0, bb2 = 0;
    for (let y = by * B; y < by * B + B; y += 2) for (let x = bx * B; x < bx * B + B; x += 2) {
      const p = y * W + x; if (!filled[p]) continue;
      n++;
      const p3 = p * 3;
      const va0 = px[p3], va1 = px[p3 + 1], va2 = px[p3 + 2];
      const vb0 = c[p3], vb1 = c[p3 + 1], vb2 = c[p3 + 2];
      a0 += va0; aa0 += va0 * va0; b0 += vb0; bb0 += vb0 * vb0;
      a1 += va1; aa1 += va1 * va1; b1 += vb1; bb1 += vb1 * vb1;
      a2 += va2; aa2 += va2 * va2; b2 += vb2; bb2 += vb2 * vb2;
    }
    sn[bk] = n;
    sa0[bk] = a0; sa1[bk] = a1; sa2[bk] = a2;
    saa0[bk] = aa0; saa1[bk] = aa1; saa2[bk] = aa2;
    sb0[bk] = b0; sb1[bk] = b1; sb2[bk] = b2;
    sbb0[bk] = bb0; sbb1[bk] = bb1; sbb2[bk] = bb2;
    if (n >= (B * B) / 4 / 2) { known[bk] = 1; knownCount++; } // at least half the block in the overlap
  }
  if (!knownCount) return { px, stats: null };
  const gain = [0, 1, 2].map(() => new Float64Array(NB2).fill(1)), off = [0, 1, 2].map(() => new Float64Array(NB2));
  for (let by = 0; by < NB; by++) for (let bx = 0; bx < NB; bx++) {
    const k = by * NB + bx; if (!known[k]) continue;
    // pool moments over the 3 x 3 known neighbourhood (96 px windows)
    let tn = 0, ta0 = 0, ta1 = 0, ta2 = 0, taa0 = 0, taa1 = 0, taa2 = 0;
    let tb0 = 0, tb1 = 0, tb2 = 0, tbb0 = 0, tbb1 = 0, tbb2 = 0;
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      const X = bx + dx, Y = by + dy; if (X < 0 || Y < 0 || X >= NB || Y >= NB) continue;
      const nbk = Y * NB + X; if (!known[nbk]) continue;
      tn += sn[nbk];
      ta0 += sa0[nbk]; taa0 += saa0[nbk]; tb0 += sb0[nbk]; tbb0 += sbb0[nbk];
      ta1 += sa1[nbk]; taa1 += saa1[nbk]; tb1 += sb1[nbk]; tbb1 += sbb1[nbk];
      ta2 += sa2[nbk]; taa2 += saa2[nbk]; tb2 += sb2[nbk]; tbb2 += sbb2[nbk];
    }
    const ta = [ta0, ta1, ta2], taa = [taa0, taa1, taa2], tb = [tb0, tb1, tb2], tbb = [tbb0, tbb1, tbb2];
    for (let ch = 0; ch < 3; ch++) {
      const ma = ta[ch] / tn, mb = tb[ch] / tn;
      const sa = Math.sqrt(Math.max(0, taa[ch] / tn - ma * ma)), sb = Math.sqrt(Math.max(0, tbb[ch] / tn - mb * mb));
      const g = sa > 6 ? clamp(sb / sa, 0.85, 1.18) : 1;
      gain[ch][k] = g; off[ch][k] = mb - g * ma;
    }
  }
  const G = gain.map((f) => fillField(f, known)), O = off.map((f) => fillField(f, known));
  // fade: exact Euclidean distance (px) from the nearest known block via 2-pass 1D EDT, O(NB^2)
  const dist = exactDistField(known);
  const A = Float64Array.from(dist, (d) => (d >= FALL_PX ? 0 : 0.5 * (1 + Math.cos((Math.PI * d) / FALL_PX))));
  const out = new Uint8Array(px.length);
  const G0 = G[0], G1 = G[1], G2 = G[2], O0 = O[0], O1 = O[1], O2 = O[2];
  let sumAbs = 0;
  for (let y = 0; y < W; y++) {
    const v = clamp((y + 0.5) / B - 0.5, 0, NB - 1);
    const y0 = Math.min(NB - 2, Math.floor(v)), fy = v - y0, mfy = 1 - fy, row = y0 * NB;
    for (let x = 0; x < W; x++) {
      const u = clamp((x + 0.5) / B - 0.5, 0, NB - 1);
      const x0 = Math.min(NB - 2, Math.floor(u)), fx = u - x0, mfx = 1 - fx;
      const k00 = row + x0, k01 = k00 + 1, k10 = k00 + NB, k11 = k10 + 1;
      const a = (A[k00] * mfx + A[k01] * fx) * mfy + (A[k10] * mfx + A[k11] * fx) * fy;
      const p = (y * W + x) * 3;
      const v0 = px[p], v1 = px[p + 1], v2 = px[p + 2];
      const g0 = (G0[k00] * mfx + G0[k01] * fx) * mfy + (G0[k10] * mfx + G0[k11] * fx) * fy;
      const o0 = (O0[k00] * mfx + O0[k01] * fx) * mfy + (O0[k10] * mfx + O0[k11] * fx) * fy;
      const r0 = v0 + a * (g0 * v0 + o0 - v0);
      sumAbs += Math.abs(r0 - v0);
      out[p] = r0 < 0 ? 0 : r0 > 255 ? 255 : Math.round(r0);
      const g1 = (G1[k00] * mfx + G1[k01] * fx) * mfy + (G1[k10] * mfx + G1[k11] * fx) * fy;
      const o1 = (O1[k00] * mfx + O1[k01] * fx) * mfy + (O1[k10] * mfx + O1[k11] * fx) * fy;
      const r1 = v1 + a * (g1 * v1 + o1 - v1);
      sumAbs += Math.abs(r1 - v1);
      out[p + 1] = r1 < 0 ? 0 : r1 > 255 ? 255 : Math.round(r1);
      const g2 = (G2[k00] * mfx + G2[k01] * fx) * mfy + (G2[k10] * mfx + G2[k11] * fx) * fy;
      const o2 = (O2[k00] * mfx + O2[k01] * fx) * mfy + (O2[k10] * mfx + O2[k11] * fx) * fy;
      const r2 = v2 + a * (g2 * v2 + o2 - v2);
      sumAbs += Math.abs(r2 - v2);
      out[p + 2] = r2 < 0 ? 0 : r2 > 255 ? 255 : Math.round(r2);
    }
  }
  return { px: out, stats: { known_blocks: knownCount, mean_abs_change: +(sumAbs / (W * W * 3)).toFixed(2) } };
}

// ---------------- minimum-cost seam ----------------
// Side s maps (p along the edge, k depth into the frame from that edge) to frame (x, y).
const SIDES = {
  top: (p, k) => [p, k], bottom: (p, k) => [p, W - 1 - k], left: (p, k) => [k, p], right: (p, k) => [W - 1 - k, p],
};
function luma(rgb) {
  const L = new Float32Array(W * W);
  for (let p = 0; p < W * W; p++) L[p] = 0.299 * rgb[p * 3] + 0.587 * rgb[p * 3 + 1] + 0.114 * rgb[p * 3 + 2];
  return L;
}
function gradMag(L, x, y) {
  const xa = Math.max(0, x - 1), xb = Math.min(W - 1, x + 1), ya = Math.max(0, y - 1), yb = Math.min(W - 1, y + 1);
  return Math.abs(L[y * W + xb] - L[y * W + xa]) + Math.abs(L[yb * W + x] - L[ya * W + x]);
}

/**
 * Seam on one side: returns { cut: Int16Array(W) depth per position, cost } or null when
 * nothing on that side overlaps the canvas. The T weight at depth k is
 * clamp((k - cut + F) / 2F, 0, 1): canvas toward the edge, the new frame inside.
 */
function sideSeam(side, T, C, filled, LT, LC) {
  const isTop = side === "top", isBottom = side === "bottom", isLeft = side === "left";
  const xOf = (p, k) => (isTop || isBottom ? p : isLeft ? k : W - 1 - k);
  const yOf = (p, k) => (isTop ? k : isBottom ? W - 1 - k : p);
  let any = 0;
  for (let p = 0; p < W; p += 8) for (let k = 0; k < K; k += 8) { any += filled[yOf(p, k) * W + xOf(p, k)]; }
  if (!any) return null;
  // per-pixel difference in the strip (row-major traversal for top/bottom to keep T/C/LT/LC sequential)
  const D = new Float32Array(W * K);
  if (isTop || isBottom) {
    for (let k = 0; k < K; k++) {
      const y = isTop ? k : W - 1 - k;
      const row = y * W;
      const ya = (y > 0 ? y - 1 : 0) * W, yb = (y < W - 1 ? y + 1 : W - 1) * W;
      for (let p = 0; p < W; p++) {
        const q = row + p;
        if (!filled[q]) { D[p * K + k] = 40; continue; }
        const q3 = q * 3;
        const d = (Math.abs(T[q3] - C[q3]) + Math.abs(T[q3 + 1] - C[q3 + 1]) + Math.abs(T[q3 + 2] - C[q3 + 2])) / 3;
        const xa = p > 0 ? p - 1 : 0, xb = p < W - 1 ? p + 1 : W - 1;
        const gt = Math.abs(LT[row + xb] - LT[row + xa]) + Math.abs(LT[yb + p] - LT[ya + p]);
        const gc = Math.abs(LC[row + xb] - LC[row + xa]) + Math.abs(LC[yb + p] - LC[ya + p]);
        D[p * K + k] = d + 0.5 * Math.abs(gt - gc);
      }
    }
  } else {
    for (let p = 0; p < W; p++) {
      const row = p * W;
      const ya = (p > 0 ? p - 1 : 0) * W, yb = (p < W - 1 ? p + 1 : W - 1) * W;
      for (let k = 0; k < K; k++) {
        const x = isLeft ? k : W - 1 - k;
        const q = row + x;
        if (!filled[q]) { D[p * K + k] = 40; continue; }
        const q3 = q * 3;
        const d = (Math.abs(T[q3] - C[q3]) + Math.abs(T[q3 + 1] - C[q3 + 1]) + Math.abs(T[q3 + 2] - C[q3 + 2])) / 3;
        const xa = x > 0 ? x - 1 : 0, xb = x < W - 1 ? x + 1 : W - 1;
        const gt = Math.abs(LT[row + xb] - LT[row + xa]) + Math.abs(LT[yb + x] - LT[ya + x]);
        const gc = Math.abs(LC[row + xb] - LC[row + xa]) + Math.abs(LC[yb + x] - LC[ya + x]);
        D[p * K + k] = d + 0.5 * Math.abs(gt - gc);
      }
    }
  }
  // cost of a cut at depth c: mean difference over the feather window [c-F, c+F]
  const cMin = F, cMax = K - 1 - F, NC = cMax - cMin + 1;
  const cost = new Float32Array(W * NC);
  const pre = new Float64Array(K + 1);
  for (let p = 0; p < W; p++) {
    for (let k = 0; k < K; k++) pre[k + 1] = pre[k] + D[p * K + k];
    for (let c = cMin; c <= cMax; c++) {
      const a = Math.max(0, c - F), b = Math.min(K, c + F + 1);
      cost[p * NC + c - cMin] = (pre[b] - pre[a]) / (b - a) + 0.01 * Math.abs(c - K / 2);
    }
  }
  // DP along the edge, the cut moves at most 1 px per step (small penalty for moving)
  const E = new Float32Array(W * NC), from = new Int8Array(W * NC);
  for (let c = 0; c < NC; c++) E[c] = cost[c];
  for (let p = 1; p < W; p++) for (let c = 0; c < NC; c++) {
    let best = E[(p - 1) * NC + c], arg = 0;
    if (c > 0 && E[(p - 1) * NC + c - 1] + 0.3 < best) { best = E[(p - 1) * NC + c - 1] + 0.3; arg = -1; }
    if (c < NC - 1 && E[(p - 1) * NC + c + 1] + 0.3 < best) { best = E[(p - 1) * NC + c + 1] + 0.3; arg = 1; }
    E[p * NC + c] = best + cost[p * NC + c]; from[p * NC + c] = arg;
  }
  let c = 0;
  for (let q = 1; q < NC; q++) if (E[(W - 1) * NC + q] < E[(W - 1) * NC + c]) c = q;
  const cut = new Int16Array(W);
  for (let p = W - 1; p >= 0; p--) { cut[p] = c + cMin; if (p) c += from[p * NC + c]; }
  // where the cut pixel really overlaps the canvas (a side neighbour's frame also covers
  // the ends of the perpendicular strips); cost is the mean over those positions only
  const real = new Uint8Array(W);
  let sum = 0, n = 0;
  for (let p = 0; p < W; p++) {
    const x = xOf(p, cut[p]), y = yOf(p, cut[p]);
    if (filled[y * W + x]) { real[p] = 1; sum += cost[p * NC + cut[p] - cMin]; n++; }
  }
  return { cut, real, cost: n ? +(sum / n).toFixed(2) : null, overlap_share: +(n / W).toFixed(3) };
}

/** Chamfer distance (px, capped) from each frame pixel to the nearest unfilled one. */
function distToUnfilled(filled, cap, W = FRAME_PX) {
  const d = new Float32Array(W * W);
  for (let p = 0; p < W * W; p++) d[p] = filled[p] ? cap : 0;
  const s2 = Math.SQRT2;
  for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) {
    const p = y * W + x; let v = d[p]; if (!v) continue;
    if (x > 0) v = Math.min(v, d[p - 1] + 1);
    if (y > 0) { v = Math.min(v, d[p - W] + 1); if (x > 0) v = Math.min(v, d[p - W - 1] + s2); if (x < W - 1) v = Math.min(v, d[p - W + 1] + s2); }
    d[p] = v;
  }
  for (let y = W - 1; y >= 0; y--) for (let x = W - 1; x >= 0; x--) {
    const p = y * W + x; let v = d[p]; if (!v) continue;
    if (x < W - 1) v = Math.min(v, d[p + 1] + 1);
    if (y < W - 1) { v = Math.min(v, d[p + W] + 1); if (x < W - 1) v = Math.min(v, d[p + W + 1] + s2); if (x > 0) v = Math.min(v, d[p + W - 1] + s2); }
    d[p] = v;
  }
  return d;
}

/**
 * Place frame `px` (raw RGB 1024 x 1024) of cell (i, j) on the canvas.
 * Returns stitch metadata for the index (tone stats, seams per side).
 */
export function placeTile(canvas, i, j, px, { tone = true, coreOnly = false } = {}) {
  const [x0, y0] = frameOrigin(i, j);
  const { rgb: C, filled } = canvas.read(x0, y0, W, W);
  let T = px instanceof Uint8Array ? px : new Uint8Array(px.buffer, px.byteOffset, px.length);
  let toneStats = null;
  if (tone) { const r = toneMatchField(T, C, filled); T = r.px; toneStats = r.stats; }
  const LT = luma(T), LC = luma(C);
  const wT = new Float32Array(W * W).fill(1);
  const seams = {};
  for (const side of Object.keys(SIDES)) {
    const s = sideSeam(side, T, C, filled, LT, LC);
    if (!s) continue;
    const isTop = side === "top", isBottom = side === "bottom", isLeft = side === "left";
    const inv2F = 1 / (2 * F);
    if (isTop || isBottom) {
      for (let k = 0; k < K; k++) {
        const row = (isTop ? k : W - 1 - k) * W;
        for (let p = 0; p < W; p++) {
          const w = clamp((k - s.cut[p] + F) * inv2F, 0, 1);
          const q = row + p;
          if (w < wT[q]) wT[q] = w;
        }
      }
    } else {
      for (let p = 0; p < W; p++) {
        const cutP = s.cut[p], row = p * W;
        for (let k = 0; k < K; k++) {
          const w = clamp((k - cutP + F) * inv2F, 0, 1);
          const q = row + (isLeft ? k : W - 1 - k);
          if (w < wT[q]) wT[q] = w;
        }
      }
    }
    if (s.cost !== null) seams[side] = { cost: s.cost, overlap_share: s.overlap_share,
      cut: Array.from({ length: W / 16 + 1 }, (_, n) => { const p = Math.min(W - 1, n * 16); return s.real[p] ? s.cut[p] : null; }) };
  }
  const dU = distToUnfilled(filled, 2 * F);
  const out = new Uint8Array(W * W * 3);
  const inv2F = 1 / (2 * F), coreEnd = HALF + CELL_PX;
  for (let y = 0; y < W; y++) {
    const yIn = y >= HALF && y < coreEnd;
    for (let x = 0; x < W; x++) {
      const q = y * W + x;
      const cw = filled[q] ? (coreOnly && !(yIn && x >= HALF && x < coreEnd) ? 1 : (1 - wT[q]) * (dU[q] * inv2F)) : 0;
      const q3 = q * 3, m = 1 - cw;
      out[q3] = Math.round(T[q3] * m + C[q3] * cw);
      out[q3 + 1] = Math.round(T[q3 + 1] * m + C[q3 + 1] * cw);
      out[q3 + 2] = Math.round(T[q3 + 2] * m + C[q3 + 2] * cw);
    }
  }
  canvas.write(x0, y0, W, W, out);
  return { tone: toneStats, seams, out };
}

// ---------------- sea tint field and blend ----------------
const smoothstep01 = (t) => { const x = clamp(t, 0, 1); return x * x * (3 - 2 * x); };
/** Soft mask (0..1) of water or surf on the canvas: 1 = water; box-blurred over 9 px. */
function waterMask(C, filled, S) {
  const W = S, m = new Float32Array(W * W);
  for (let q = 0; q < W * W; q++) {
    if (!filled[q]) { m[q] = 1; continue; }
    const r = C[q * 3], g = C[q * 3 + 1], b = C[q * 3 + 2];
    m[q] = isWater(r, g, b) || isSurf(r, g, b) ? 1 : 0;
  }
  // erode-ish: a pixel counts as water only when its 9 x 9 neighbourhood is mostly water
  const R = 4, tmp = new Float32Array(W * W), out = new Float32Array(W * W);
  for (let y = 0; y < W; y++) { let s = 0; for (let x = -R; x < W + R; x++) {
    if (x + R < W && x + R >= 0) s += m[y * W + x + R];
    if (x - R - 1 >= 0 && x - R - 1 < W) s -= m[y * W + x - R - 1];
    if (x >= 0 && x < W) tmp[y * W + x] = s / (2 * R + 1);
  } }
  for (let x = 0; x < W; x++) { let s = 0; for (let y = -R; y < W + R; y++) {
    if (y + R < W && y + R >= 0) s += tmp[(y + R) * W + x];
    if (y - R - 1 >= 0 && y - R - 1 < W) s -= tmp[(y - R - 1) * W + x];
    if (y >= 0 && y < W) out[y * W + x] = smoothstep01((s / (2 * R + 1) - 0.6) / 0.35);
  } }
  return out;
}
/**
 * Fit one smooth RGB offset field for all procedural sea cells to the model-drawn water
 * already on the canvas around them. Returns tint(X, Y) or null.
 */
export function fitSeaTint(canvas, seaCells) {
  if (!seaCells.length) return null;
  const S = 64; // field cell size, canvas px
  let minI = Infinity, maxI = -Infinity, minJ = Infinity, maxJ = -Infinity;
  for (let k = 0; k < seaCells.length; k++) {
    const ci = seaCells[k].i, cj = seaCells[k].j;
    if (ci < minI) minI = ci; if (ci > maxI) maxI = ci;
    if (cj < minJ) minJ = cj; if (cj > maxJ) maxJ = cj;
  }
  const gx0 = Math.floor(((minI - 1) * CELL_PX) / S), gy0 = Math.floor(((minJ - 1) * CELL_PX) / S);
  const GW = Math.ceil(((maxI - minI + 2) * CELL_PX) / S) + 1, GH = Math.ceil(((maxJ - minJ + 2) * CELL_PX) / S) + 1;
  const sum = [0, 1, 2].map(() => new Float64Array(GW * GH)), cnt = new Float64Array(GW * GH);
  for (const c of seaCells) {
    const [x0, y0] = frameOrigin(c.i, c.j);
    const { rgb, filled } = canvas.read(x0, y0, W, W);
    if (!filled.some(Boolean)) continue;
    const sea = drawSea(c.i, c.j);
    for (let y = 0; y < W; y += 2) for (let x = 0; x < W; x += 2) {
      const q = y * W + x; if (!filled[q]) continue;
      const r = rgb[q * 3], g = rgb[q * 3 + 1], b = rgb[q * 3 + 2];
      const sr = sea[q * 3], sg = sea[q * 3 + 1], sb = sea[q * 3 + 2];
      if (!isWater(r, g, b) || sr + sg + sb > 560) continue; // water on the canvas, no foam in the sea
      const k = (Math.floor((y0 + y) / S) - gy0) * GW + (Math.floor((x0 + x) / S) - gx0);
      sum[0][k] += r - sr; sum[1][k] += g - sg; sum[2][k] += b - sb; cnt[k]++;
    }
  }
  const known = Array.from(cnt, (n) => n >= 64);
  if (!known.some(Boolean)) return null;
  // membrane fill on the GW x GH grid, then a wide smooth (low frequency only)
  const fields = sum.map((s) => {
    const v = Float64Array.from(s, (x, k) => (known[k] ? x / cnt[k] : 0));
    for (let it = 0; it < 600; it++) for (let y = 0; y < GH; y++) for (let x = 0; x < GW; x++) {
      const k = y * GW + x; if (known[k]) continue;
      let a = 0, n = 0;
      if (x > 0) { a += v[k - 1]; n++; } if (x < GW - 1) { a += v[k + 1]; n++; }
      if (y > 0) { a += v[k - GW]; n++; } if (y < GH - 1) { a += v[k + GW]; n++; }
      v[k] = a / n;
    }
    let a = v;
    for (let p = 0; p < 8; p++) {
      const b = new Float64Array(a.length);
      for (let y = 0; y < GH; y++) for (let x = 0; x < GW; x++) {
        let s2 = 0, n = 0;
        for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
          const X = x + dx, Y = y + dy; if (X < 0 || Y < 0 || X >= GW || Y >= GH) continue;
          const wt = (dx ? 1 : 2) * (dy ? 1 : 2); s2 += wt * a[Y * GW + X]; n += wt;
        }
        b[y * GW + x] = s2 / n;
      }
      a = b;
    }
    return a;
  });
  return offsetSampler({ S, gx0, gy0, GW, GH, fields });
}

/**
 * Place stored frames [{ id, i, j, buf, sha?, riverRecolour? }] in the given order with the
 * seam stitcher, filling meta[id]. Incremental (#125, stitchcache.mjs): each placement is
 * keyed by its own inputs and the output hashes of the 8-neighbours placed before it; a key
 * in the cache is not recomputed, its stored output frame is written. Returns the number
 * of frames actually stitched.
 */
export async function placeFrames(canvas, cells, meta, { cache = new StepCache(null), code = stitchCodeHash(), ns = "place", log = () => {}, coreOnly = () => false } = {}) {
  const placed = new Map(); // "i,j" -> { rank, id, out }
  let computed = 0;
  for (const c of cells) {
    const earlier = [];
    for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
      const p = (di || dj) && placed.get(`${c.i + di},${c.j + dj}`);
      if (p) earlier.push(p);
    }
    earlier.sort((a, b) => a.rank - b.rank);
    const sha = c.sha ?? sha256(c.buf);
    const only = coreOnly(c);
    const key = sha256(JSON.stringify([ns, code, c.id, c.i, c.j, sha, c.riverRecolour ? RIVER_RECOLOUR : null, only, earlier.map((e) => [e.id, e.out])]));
    let m, out;
    const hit = await cache.get(key, W, W);
    if (hit) {
      canvas.write(...frameOrigin(c.i, c.j), W, W, hit.rgb);
      m = hit.meta; out = hit.out;
    } else {
      computed++;
      const raw = await sharp(c.buf).removeAlpha().resize(W, W, { fit: "fill" }).raw().toBuffer();
      let px = new Uint8Array(raw.buffer, raw.byteOffset, raw.length), river = null;
      // river cells drawn before the river prompt: recolour their river water (river.mjs)
      if (c.riverRecolour) {
        const r = recolourRiver(c.i, c.j, px);
        if (r) { px = r.px; river = { recolour: RIVER_RECOLOUR, changed_share: r.changed_share }; }
      }
      const { out: frame, ...rest } = placeTile(canvas, c.i, c.j, px, { coreOnly: only });
      m = rest;
      if (river) m.river = river;
      out = sha256(frame);
      await cache.put(key, frame, W, W, m, { out });
      log(`${c.id}: tone ${m.tone ? m.tone.mean_abs_change : "-"}, seams ${Object.entries(m.seams).map(([s, v]) => `${s} ${v.cost}`).join(", ") || "-"}`);
    }
    m.inputs = { place: key, out };
    meta[c.id] = m;
    placed.set(`${c.i},${c.j}`, { rank: placed.size, id: c.id, out });
  }
  await cache.flush();
  return computed;
}

// ---------------- whole set ----------------
/**
 * Stitch cells [{ id, i, j, buf (stored tile), sea }] in the given order; model cells
 * first, then procedural sea cells. Returns { canvas, meta }.
 */
export async function stitchAll(cells, { log = () => {}, osmWater = true, cache = new StepCache(null), timings = {}, tintEps = 0 } = {}) {
  const canvas = new Canvas();
  const meta = {};
  const model = cells.filter((c) => !c.sea), sea = cells.filter((c) => c.sea);
  // a model frame reaches 64 px past its core, a sea blend window 256 px: only the 8
  // neighbours of a sea cell can put model pixels into its window
  const modelIds = new Set(model.map((c) => `${c.i},${c.j}`));
  const nextToModel = (c) => [-1, 0, 1].some((di) => [-1, 0, 1].some((dj) => modelIds.has(`${c.i + di},${c.j + dj}`)));
  const code = stitchCodeHash();
  let t = Date.now();
  const computed = await placeFrames(canvas, model, meta, { cache, code, ns: "place", log,
    coreOnly: (c) => osmWater && cellSeaShare(c.i, c.j) >= SEA_CELL_SHARE });
  timings.place = Date.now() - t;
  log(`placement: ${model.length} model cells, ${computed} stitched, ${model.length - computed} from the cache (${(timings.place / 1000).toFixed(1)} s) [rss ${(process.memoryUsage().rss / 2 ** 30).toFixed(2)} GB]`);
  t = Date.now();
  const regionSha = (x0, y0, w, h) => { const { rgb, filled } = canvas.read(x0, y0, w, h); return sha256(rgb, filled); };
  const tintCache = new Map();
  const tintsOf = (key) => {
    if (!tintCache.has(key)) tintCache.set(key, key ? loadTints(cache, key) : null);
    return tintCache.get(key);
  };
  const tintOk = (old, cur, x0, y0, w, h, kinds) => !!old && kinds.every((k) => tintDelta(old[k], cur[k], x0, y0, w, h) <= tintEps);
  const stats = { water: [0, 0], open: [0, 0], blend: [0, 0] }; // [reused, computed]
  let tint = null, tk = null, cur = null;
  const waterKeyOf = new Map(), seaKeyOf = new Map();
  const threads = defaultThreads();
  let pool = null;
  const getPool = () => (pool ??= createWorkerPool(threads));
  try {
    if (osmWater) {
      const wetKey = sha256(JSON.stringify(["wetcells", code]));
      const wetMap = cache.getJson(wetKey) ?? {};
      let wetNew = false;
      for (const c of model) if (!(c.id in wetMap)) { wetMap[c.id] = isCellWet(c.i, c.j); wetNew = true; }
      if (wetNew || !cache.read) cache.putJson(wetKey, wetMap); else cache.keep(wetKey);
      const wetModel = model.filter((c) => wetMap[c.id]);
      const wet = [...wetModel, ...sea.filter((c) => nextToModel(c))];
      const extent = [...wetModel, ...sea];
      tk = sha256(JSON.stringify(["tints", code, extent.map((c) => c.id), wetModel.map((c) => [c.id, regionSha(c.i * CELL_PX - CELL_PX / 2, c.j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX)])]));
      cur = tintsOf(tk);
      if (!cur) {
        if (wetModel.length >= 2 && threads > 1) {
          const grid = tintFieldGrid(extentOf(extent), 64);
          const nBins = grid.GW * grid.GH;
          const seaSum = [0, 1, 2].map(() => new Float64Array(nBins)), seaCnt = new Float64Array(nBins);
          const rivSum = [0, 1, 2].map(() => new Float64Array(nBins)), rivCnt = new Float64Array(nBins);
          const wp = getPool();
          for (let off = 0; off < wetModel.length; off += SEA_CHUNK) {
            const part = wetModel.slice(off, off + SEA_CHUNK);
            const samples = await wp.map(part, (c) => {
              const { rgb, filled } = canvas.read(c.i * CELL_PX - CELL_PX / 2, c.j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX);
              return { kind: "tint", payload: { i: c.i, j: c.j, rgb, filled, grid }, transfer: [rgb.buffer, filled.buffer] };
            });
            for (const s of samples) {
              if (!s) continue;
              for (let m = 0; m < s.seaK.length; m++) {
                const k = s.seaK[m], o = m * 3;
                seaSum[0][k] += s.seaD[o]; seaSum[1][k] += s.seaD[o + 1]; seaSum[2][k] += s.seaD[o + 2]; seaCnt[k]++;
              }
              for (let m = 0; m < s.rivK.length; m++) {
                const k = s.rivK[m], o = m * 3;
                rivSum[0][k] += s.rivD[o]; rivSum[1][k] += s.rivD[o + 1]; rivSum[2][k] += s.rivD[o + 2]; rivCnt[k]++;
              }
            }
          }
          cur = {
            seaTint: solveOffsetField(seaSum, seaCnt, grid),
            riverTint: solveOffsetField(rivSum, rivCnt, grid, { minCount: 24 }),
          };
        } else {
          cur = fitWaterTints(canvas, wetModel, extent);
        }
        saveTints(cache, tk, cur); tintCache.set(tk, cur);
      }
      tint = cur.seaTint;
      timings.tints = Date.now() - t;
      const wetIds = new Set(wet.map((c) => c.id)), M = WATER_MARGIN;
      const plan = wet.map((c) => {
        const nb = [];
        for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) nb.push(wetIds.has(cellId(c.i + di, c.j + dj)) ? 1 : 0);
        const key = sha256(JSON.stringify(["water", code, c.id, !!c.sea, nb, regionSha(c.i * CELL_PX - CELL_PX / 2 - M, c.j * CELL_PX - CELL_PX / 2 - M, CELL_PX + 2 * M, CELL_PX + 2 * M)]));
        const e = cache.getJson(key);
        const reuse = !!e && tintOk(tintsOf(e.extra?.tint), cur, c.i * CELL_PX - CELL_PX / 2, c.j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX, ["seaTint", "riverTint"]);
        return { c, key, reuse };
      });
      const need = new Set();
      for (const p of plan) if (!p.reuse) for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) need.add(cellId(p.c.i + di, p.c.j + dj));
      const needCells = wet.filter((c) => need.has(c.id));
      const classes = new Map();
      if (needCells.length >= 2 && threads > 1) {
        const M_CLS = LINE_R, WS_CLS = CELL_PX + 2 * M_CLS;
        const wp = getPool();
        for (let off = 0; off < needCells.length; off += SEA_CHUNK) {
          const part = needCells.slice(off, off + SEA_CHUNK);
          const resCls = await wp.map(part, (c) => {
            const { rgb, filled } = canvas.read(c.i * CELL_PX - CELL_PX / 2 - M_CLS, c.j * CELL_PX - CELL_PX / 2 - M_CLS, WS_CLS, WS_CLS);
            return { kind: "classify", payload: { rgb, filled }, transfer: [rgb.buffer, filled.buffer] };
          });
          part.forEach((c, k) => classes.set(c.id, resCls[k]));
        }
      } else {
        for (const c of needCells) classes.set(c.id, classifyCore(canvas, c.i, c.j));
      }

      const waterTodo = plan.filter((p) => !p.reuse);
      const parallelWater = waterTodo.length >= 2 && threads > 1;
      if (parallelWater) {
        const wp = getPool();
        wp.setState("seaTint", cur.seaTint?.state ?? null);
        wp.setState("riverTint", cur.riverTint?.state ?? null);
      }
      const waterOut = new Map();
      let waterTodoPos = 0;
      const prefetchWaterChunk = async () => {
        const part = waterTodo.slice(waterTodoPos, waterTodoPos + SEA_CHUNK);
        waterTodoPos += part.length;
        const WS = CELL_PX + 2 * M;
        const filledByIdx = new Array(part.length);
        const wp = getPool();
        const resWater = await wp.map(part, (p, idx) => {
          const { c } = p;
          const x0 = c.i * CELL_PX - CELL_PX / 2, y0 = c.j * CELL_PX - CELL_PX / 2;
          const { rgb: Cv, filled } = canvas.read(x0 - M, y0 - M, WS, WS);
          const vBuf = buildCompositeClasses(Cv, filled, c.i, c.j, classes, cellId);
          const coreRgb = extractCompositeCoreRgb(Cv);
          const coreFilled = new Uint8Array(CELL_PX * CELL_PX);
          for (let y = 0; y < CELL_PX; y++) coreFilled.set(filled.subarray((y + M) * WS + M, (y + M) * WS + M + CELL_PX), y * CELL_PX);
          filledByIdx[idx] = coreFilled;
          return {
            kind: "water",
            payload: {
              i: c.i, j: c.j, vBuf, coreRgb,
              seaTintKey: cur.seaTint ? "seaTint" : null,
              riverTintKey: cur.riverTint ? "riverTint" : null,
            },
            transfer: [vBuf.buffer, coreRgb.buffer],
            stateKeys: [cur.seaTint ? "seaTint" : null, cur.riverTint ? "riverTint" : null],
          };
        });
        part.forEach((p, idx) => waterOut.set(p.c.id, { res: resWater[idx], coreFilled: filledByIdx[idx] }));
      };

      for (const { c, key, reuse } of plan) {
        const x0 = c.i * CELL_PX - CELL_PX / 2, y0 = c.j * CELL_PX - CELL_PX / 2;
        let r;
        if (reuse) {
          const hit = await cache.get(key, CELL_PX, CELL_PX);
          if (!hit) throw new CacheError(`water ${c.id}`);
          r = hit.meta.r;
          if (hit.rgb) canvas.write(x0, y0, CELL_PX, CELL_PX, hit.rgb, canvas.read(x0, y0, CELL_PX, CELL_PX).filled);
          stats.water[0]++;
        } else {
          if (parallelWater) {
            if (!waterOut.has(c.id)) await prefetchWaterChunk();
            const entry = waterOut.get(c.id);
            waterOut.delete(c.id);
            if (entry.res) {
              canvas.write(x0, y0, CELL_PX, CELL_PX, entry.res.out, entry.coreFilled);
              r = entry.res.stats;
            } else {
              r = null;
            }
          } else {
            r = compositeWater(canvas, c.i, c.j, { classes, cellIdOf: cellId, seaTint: cur.seaTint, riverTint: cur.riverTint });
          }
          await cache.put(key, r ? canvas.read(x0, y0, CELL_PX, CELL_PX).rgb : null, CELL_PX, CELL_PX, { r }, { extra: { tint: tk } });
          stats.water[1]++;
          if (r && !c.sea) log(`${c.id}: ${OSM_WATER_MODEL}, OSM water ${r.osm_water_share}, replaced ${r.replaced_share}`);
        }
        if (r && !c.sea) meta[c.id].osm_water = r;
        if (c.sea) waterKeyOf.set(c.id, key); else meta[c.id].inputs.water = key;
      }
      await cache.flush();
      timings.water = Date.now() - t - timings.tints;
      log(`water: ${wet.length} cells, ${stats.water[1]} composited, ${stats.water[0]} from the cache (${((Date.now() - t) / 1000).toFixed(1)} s with the tint fit) [rss ${(process.memoryUsage().rss / 2 ** 30).toFixed(2)} GB]`);
    }
    t = Date.now();
    const cacheSea = osmWater;
    if (!tint && sea.some(nextToModel)) tint = fitSeaTint(canvas, sea.filter(nextToModel));
    if (tint?.state && pool) pool.setState("seaTint", tint.state);
    const far = sea.filter((c) => !nextToModel(c));
    const farKey = (c) => sha256(JSON.stringify(["opensea", code, c.id]));
    if (cacheSea) for (const c of far) seaKeyOf.set(c.id, farKey(c));
    const farReuse = new Set(cacheSea ? far.filter((c) => {
      const e = cache.getJson(farKey(c));
      return !!e && tintOk(tintsOf(e.extra?.tint), cur, c.i * CELL_PX - CELL_PX / 2, c.j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX, ["seaTint"]);
    }).map((c) => c.id) : []);
    const farTodo = far.filter((c) => !farReuse.has(c.id));
    const farIds = new Set(farTodo.map((c) => c.id)), farById = new Map();
    let farNext = 0;
    const farChunk = async () => {
      const part = farTodo.slice(farNext, farNext + SEA_CHUNK);
      farNext += part.length;
      const wp = getPool();
      const px = await wp.map(part, (c) => ({
        kind: "sea",
        payload: { X0: c.i * CELL_PX - CELL_PX / 2, Y0: c.j * CELL_PX - CELL_PX / 2, w: CELL_PX, h: CELL_PX },
      }));
      part.forEach((c, k) => farById.set(c.id, px[k]));
    };

    const S = W + 2 * SEA_MARGIN;
    const blendQueue = sea.filter((c) => !farReuse.has(c.id) && !farIds.has(c.id));
    const blendPosOf = new Map(blendQueue.map((c, idx) => [c.id, idx]));
    const blendPrefetched = new Map();
    let blendRamp = !cacheSea || !cache.read ? SEA_CHUNK : 1;
    const prefetchBlend = async (fromIdx, count) => {
      const part = blendQueue.slice(fromIdx, fromIdx + count);
      if (part.length < 2 || threads <= 1 || (tint && !tint.state)) return;
      const wp = getPool();
      if (tint?.state) wp.setState("seaTint", tint.state);
      const tintKey = tint ? "seaTint" : null;
      const bufs = await wp.map(part, (c) => {
        const [fx, fy] = frameOrigin(c.i, c.j);
        return {
          kind: "seaDraw",
          payload: { X0: fx - SEA_MARGIN, Y0: fy - SEA_MARGIN, w: S, h: S, tintKey },
          stateKeys: tintKey ? [tintKey] : [],
        };
      });
      part.forEach((c, k) => blendPrefetched.set(c.id, bufs[k]));
    };

    for (const c of sea) {
      let r;
      if (farReuse.has(c.id)) {
        const hit = await cache.get(farKey(c), CELL_PX, CELL_PX);
        if (!hit) throw new CacheError(`open sea ${c.id}`);
        canvas.write(c.i * CELL_PX - CELL_PX / 2, c.j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX, hit.rgb);
        r = hit.meta.r; stats.open[0]++;
      } else if (farIds.has(c.id)) {
        if (!farById.has(c.id)) await farChunk();
        r = drawSeaCore(canvas, c.i, c.j, tint, farById.get(c.id));
        farById.delete(c.id);
        if (cacheSea) await cache.put(farKey(c), readCore(canvas, c.i, c.j), CELL_PX, CELL_PX, { r }, { extra: { tint: tk } });
        stats.open[1]++;
      } else {
        const [fx, fy] = frameOrigin(c.i, c.j), x0 = fx - SEA_MARGIN, y0 = fy - SEA_MARGIN;
        const key = cacheSea && sha256(JSON.stringify(["seablend", code, c.id, regionSha(x0, y0, S, S)]));
        if (key) seaKeyOf.set(c.id, key);
        const e = key && cache.getJson(key);
        const hit = e && tintOk(tintsOf(e.extra?.tint), cur, x0, y0, S, S, ["seaTint"]) ? await cache.get(key, S, S) : null;
        if (hit) {
          blendPrefetched.delete(c.id);
          blendRamp = !cacheSea || !cache.read ? SEA_CHUNK : 1;
          canvas.write(x0, y0, S, S, hit.rgb, seaMask(canvas.read(x0, y0, S, S).filled, S));
          r = hit.meta.r; stats.blend[0]++;
        } else {
          let preT = blendPrefetched.get(c.id) || null;
          blendPrefetched.delete(c.id);
          if (!preT) {
            if (blendRamp > 1) await prefetchBlend(blendPosOf.get(c.id), blendRamp);
            preT = blendPrefetched.get(c.id) || null;
            blendPrefetched.delete(c.id);
            blendRamp = Math.min(SEA_CHUNK, blendRamp * 4);
          }
          const { out, ...rest } = placeSea(canvas, c.i, c.j, tint, preT);
          r = rest;
          if (key) await cache.put(key, out, S, S, { r }, { extra: { tint: tk } });
          stats.blend[1]++;
          log(`${c.id}: procedural sea, blended ${r.blended_px} px`);
        }
      }
      meta[c.id] = { tone: null, seams: {}, sea: { ...r }, inputs: { water: waterKeyOf.get(c.id), sea: seaKeyOf.get(c.id) } };
      meta[c.id].sea.tint_at_centre = tint ? tint(c.i * CELL_PX, c.j * CELL_PX).map((v) => +v.toFixed(1)) : null;
    }
    await cache.flush();
    timings.sea = Date.now() - t;
    if (canvas.maxBlocks) log(`canvas: at most ${canvas.maxBlocks} blocks in memory; ${canvas.paged.out} paged out, ${canvas.paged.in} in`);
    log(`open sea: ${far.length} far cells (${stats.open[1]} drawn, ${stats.open[0]} from the cache), ${sea.length - far.length} blended (${stats.blend[1]} drawn, ${stats.blend[0]} from the cache) (${(timings.sea / 1000).toFixed(1)} s) [rss ${(process.memoryUsage().rss / 2 ** 30).toFixed(2)} GB]`);
    return { canvas, meta, stats, placed: computed, modelCount: model.length };
  } finally {
    if (pool) await pool.close();
  }
}

/** Far open-sea cores computed per batch of worker jobs (bounds the float buffers held at once). */
const SEA_CHUNK = 16;

/** A cache entry that was there when planned could not be read: rerun without the cache. */
export class CacheError extends Error {}

/** Store / load the two tint fields of a fit (water.mjs fitWaterTints) by key. */
function saveTints(cache, key, t) {
  const kinds = ["seaTint", "riverTint"], head = {}, arrays = [];
  for (const k of kinds) {
    const s = t[k]?.state;
    head[k] = s ? { S: s.S, gx0: s.gx0, gy0: s.gy0, GW: s.GW, GH: s.GH } : null;
    if (s) arrays.push(...s.fields);
  }
  cache.putArrays(key, head, arrays);
}
function loadTints(cache, key) {
  const r = cache.getArrays(key);
  if (!r) return null;
  const out = {};
  let n = 0;
  for (const k of ["seaTint", "riverTint"]) out[k] = r.head[k] ? offsetSampler({ ...r.head[k], fields: r.arrays.slice(n, (n += 3)) }) : null;
  return out;
}
/**
 * Largest per-channel difference between two fitted offset fields over the bins that the
 * pixels of a region sample (bilinear, so it bounds the difference at every pixel).
 * Infinity when they cannot be compared.
 */
export function tintDelta(a, b, x0, y0, w, h) {
  if (!a && !b) return 0;
  if (!a?.state || !b?.state) return Infinity;
  const A = a.state, B = b.state;
  if (A.S !== B.S || A.gx0 !== B.gx0 || A.gy0 !== B.gy0 || A.GW !== B.GW || A.GH !== B.GH) return Infinity;
  if (A.fields === B.fields) return 0;
  const bx = (X) => clamp(Math.floor(X / A.S - A.gx0 - 0.5), 0, A.GW - 1), by = (Y) => clamp(Math.floor(Y / A.S - A.gy0 - 0.5), 0, A.GH - 1);
  const xa = bx(x0), xb = Math.min(A.GW - 1, bx(x0 + w) + 1), ya = by(y0), yb = Math.min(A.GH - 1, by(y0 + h) + 1);
  let m = 0;
  for (let ch = 0; ch < 3; ch++) {
    const fa = A.fields[ch], fb = B.fields[ch];
    for (let y = ya; y <= yb; y++) for (let x = xa; x <= xb; x++) { const d = Math.abs(fa[y * A.GW + x] - fb[y * A.GW + x]); if (d > m) m = d; }
  }
  return m;
}

/**
 * Place procedural sea cell (i, j). The sea is drawn over its frame plus SEA_MARGIN px on
 * every side (it is procedural, so it exists everywhere) and blended in with a wide ramp
 * from the region border (sea weight 0) to SEA_RAMP px inside it (weight 1). Canvas
 * pixels that are not water or surf (sand, rocks, land) are kept. So the sea reaches
 * SEA_MARGIN + 64 px into the water of neighbouring model-drawn cells and fades
 * into their surf instead of meeting it at a cut.
 */
export const SEA_MARGIN = 192, SEA_RAMP = 512, SEA_EDGE_FADE = 96;
export function placeSea(canvas, i, j, tint, preT = null) {
  const S = W + 2 * SEA_MARGIN;
  const [fx, fy] = frameOrigin(i, j), x0 = fx - SEA_MARGIN, y0 = fy - SEA_MARGIN;
  const { rgb: C, filled } = canvas.read(x0, y0, S, S);
  const T = preT || drawSeaRegion(x0, y0, S, S, { tint });
  const wm = waterMask(C, filled, S);
  // where the canvas itself ends inside the region (a model frame's outer edge), fade it out
  const dU = distToUnfilled(filled, SEA_EDGE_FADE, S);
  const out = new Uint8Array(S * S * 3);
  let blended = 0;
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const q = y * S + x;
    const d = Math.min(x, y, S - 1 - x, S - 1 - y);
    // sea weight: the ramp from the region border, raised toward 1 where the canvas ends,
    // and always scaled by the water mask so sand, rocks and land are kept as they are
    const ws = filled[q] ? wm[q] * (1 - (1 - smoothstep01(d / SEA_RAMP)) * smoothstep01(dU[q] / SEA_EDGE_FADE)) : 1;
    if (filled[q] && ws < 1) blended++;
    const q3 = q * 3, m = 1 - ws;
    out[q3] = Math.round(T[q3] * ws + C[q3] * m);
    out[q3 + 1] = Math.round(T[q3 + 1] * ws + C[q3 + 1] * m);
    out[q3 + 2] = Math.round(T[q3 + 2] * ws + C[q3 + 2] * m);
  }
  canvas.write(x0, y0, S, S, out, seaMask(filled, S));
  return { blended_px: blended, out };
}
/** Pixels placeSea writes: its frame, and outside it only where the canvas already had content. */
export function seaMask(filled, S = W + 2 * SEA_MARGIN) {
  const mask = new Uint8Array(S * S);
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const inFrame = x >= SEA_MARGIN && y >= SEA_MARGIN && x < SEA_MARGIN + W && y < SEA_MARGIN + W;
    mask[y * S + x] = inFrame || filled[y * S + x] ? 1 : 0;
  }
  return mask;
}

/** Procedural sea straight into the core of cell (i, j) (cells with no model-drawn neighbour). */
export function drawSeaCore(canvas, i, j, tint, pre = null) {
  const x0 = i * CELL_PX - CELL_PX / 2, y0 = j * CELL_PX - CELL_PX / 2;
  let px;
  if (!pre) px = drawSeaRegion(x0, y0, CELL_PX, CELL_PX, { tint });
  else {
    // the worker's untinted floats + the tint, exactly as drawSeaRegion computes it
    px = Buffer.alloc(CELL_PX * CELL_PX * 3);
    const tintBuf = new Float64Array(3);
    const tintInto = tint?.into || null;
    for (let y = 0; y < CELL_PX; y++) for (let x = 0; x < CELL_PX; x++) {
      const q = y * CELL_PX + x, q3 = q * 3;
      let t0 = 0, t1 = 0, t2 = 0;
      if (tint) {
        const keep = pre.keep[q];
        if (tintInto) {
          tintInto(x0 + x, y0 + y, tintBuf);
          t0 = tintBuf[0] * keep; t1 = tintBuf[1] * keep; t2 = tintBuf[2] * keep;
        } else {
          const t = tint(x0 + x, y0 + y);
          if (t) { t0 = t[0] * keep; t1 = t[1] * keep; t2 = t[2] * keep; }
        }
      }
      const v0 = pre.rgb[q3] + t0, v1 = pre.rgb[q3 + 1] + t1, v2 = pre.rgb[q3 + 2] + t2;
      px[q3] = v0 < 0 ? 0 : v0 > 255 ? 255 : Math.round(v0);
      px[q3 + 1] = v1 < 0 ? 0 : v1 > 255 ? 255 : Math.round(v1);
      px[q3 + 2] = v2 < 0 ? 0 : v2 > 255 ? 255 : Math.round(v2);
    }
  }
  canvas.write(x0, y0, CELL_PX, CELL_PX, px);
  return { blended_px: 0, direct: true };
}

/** Raw RGB 896 x 896 core of cell (i, j) from the canvas. */
export function readCore(canvas, i, j) {
  return canvas.read(i * CELL_PX - CELL_PX / 2, j * CELL_PX - CELL_PX / 2, CELL_PX, CELL_PX).rgb;
}

/** Mosaic of cores at `scale` with optional seam paths drawn on top. */
export async function coreMosaic(cores, scale, { seams = null, background = [232, 228, 220] } = {}) {
  let i0 = Infinity, j0 = Infinity, i1 = -Infinity, j1 = -Infinity;
  for (let k = 0; k < cores.length; k++) {
    const ci = cores[k].i, cj = cores[k].j;
    if (ci < i0) i0 = ci; if (ci > i1) i1 = ci;
    if (cj < j0) j0 = cj; if (cj > j1) j1 = cj;
  }
  const cp = Math.round(CELL_PX * scale);
  const width = (i1 - i0 + 1) * cp, height = (j1 - j0 + 1) * cp;
  const out = Buffer.alloc(width * height * 3, Buffer.from(background));
  const conc = Math.max(4, Math.min(12, defaultThreads() * 2));
  let idx = 0;
  const worker = async () => {
    while (idx < cores.length) {
      const c = cores[idx++];
      const rgb = c.rgb ?? c.getRgb();
      const tile = await sharp(rgb, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } })
        .resize(cp, cp, { kernel: "lanczos3" })
        .raw()
        .toBuffer();
      const ox = (c.i - i0) * cp, oy = (c.j - j0) * cp;
      const rowBytes = cp * 3;
      for (let y = 0; y < cp; y++) {
        const dstOff = ((oy + y) * width + ox) * 3;
        tile.copy(out, dstOff, y * rowBytes, (y + 1) * rowBytes);
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(conc, cores.length) }, worker));
  let img = sharp(out, { raw: { width, height, channels: 3 } });
  if (seams) {
    // seam paths: canvas-global polylines, converted to mosaic px
    const ox = (i0 * CELL_PX - CELL_PX / 2), oy = (j0 * CELL_PX - CELL_PX / 2);
    const lines = seams.map((pts) => `<polyline fill="none" stroke="#ff2d55" stroke-width="1.5" points="${pts.map(([X, Y]) => `${((X - ox) * scale).toFixed(1)},${((Y - oy) * scale).toFixed(1)}`).join(" ")}"/>`);
    const svg = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${lines.join("")}</svg>`);
    img = img.composite([{ input: svg, left: 0, top: 0 }]);
  }
  return { img, width, height, i0, j0 };
}

/** Seam paths of one placed cell as canvas-global polylines. */
export function seamPolylines(i, j, seams) {
  const [x0, y0] = frameOrigin(i, j);
  const out = [];
  for (const [side, s] of Object.entries(seams)) {
    let run = [];
    s.cut.forEach((k, n) => {
      if (k === null) { if (run.length > 1) out.push(run); run = []; return; }
      const [x, y] = SIDES[side](Math.min(W - 1, n * 16), k);
      run.push([x0 + x, y0 + y]);
    });
    if (run.length > 1) out.push(run);
  }
  return out;
}

// ---------------- base layer (#137) ----------------
/**
 * Stitch the base-layer frames (tiles/base/, base.mjs) with the same seam stitcher on a
 * base canvas (1 px = 8 canvas px), and write one 896 px core per base cell to
 * stitched/base/<id>.webp. Returns the `base` entry of index.json, or null.
 */
const BASE_Z6_PX = CELL_PX * 2; // 1792 px base core at z 6 (1.0 m/px)
const BASE_Z6_MPP = BASE_MPP / 2; // 1.0 m/px

export async function stitchBase(T, OUT, log = () => {}, { cache = new StepCache(null), prev = null, force = false } = {}) {
  const p = path.join(T, "base", "index.json");
  if (!fs.existsSync(p)) return null;
  const st = JSON.parse(fs.readFileSync(p, "utf8"));
  const r = baseRect();
  const canvas = new Canvas(), cells = {};
  try {
    fs.mkdirSync(path.join(OUT, "base"), { recursive: true });
    const frames = [];
    for (const c of baseOrder(r)) {
      const s = st.cells?.[c.id];
      if (!s?.file || !["done", "flagged"].includes(s.status)) continue;
      const f = path.join(T, s.file);
      if (!fs.existsSync(f)) continue;
      const buf = fs.readFileSync(f);
      frames.push({ id: c.id, i: c.i, j: c.j, buf, sha: sha256(buf), s });
    }
    const meta = {};
    const computed = await placeFrames(canvas, frames, meta, { cache, ns: "base" });
    const hiresFiles = new Map();
    for (const c of frames) {
      const hf = path.join(T, "stitched-2k", "base", `${c.id}.webp`);
      if (fs.existsSync(hf)) hiresFiles.set(c.id, hf);
    }
    const useZ6 = frames.length > 0 && hiresFiles.size === frames.length;
    const outCorePx = useZ6 ? BASE_Z6_PX : CELL_PX;
    const outMpp = useZ6 ? BASE_Z6_MPP : BASE_MPP;
    let written = 0;
    for (const c of frames) cells[c.id] = null;
    let frameIdx = 0;
    const baseConc = Math.max(1, Math.min(defaultThreads(), frames.length));
    await Promise.all(Array.from({ length: baseConc }, async () => {
      while (frameIdx < frames.length) {
        const c = frames[frameIdx++];
        const file = path.join("base", `${c.id}.webp`), m = meta[c.id];
        let rgb = readCore(canvas, c.i, c.j);
        if (useZ6) {
          const hf = hiresFiles.get(c.id);
          rgb = hf
            ? await sharp(fs.readFileSync(hf)).removeAlpha().resize(BASE_Z6_PX, BASE_Z6_PX, { fit: "fill", kernel: sharp.kernel.lanczos3 }).raw().toBuffer()
            : await sharp(rgb, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(BASE_Z6_PX, BASE_Z6_PX, { kernel: sharp.kernel.lanczos3 }).raw().toBuffer();
        }
        const core = sha256(rgb);
        if (await writeCore(rgb, path.join(OUT, file), core, force ? null : prev?.cells?.[c.id], outCorePx)) written++;
        cells[c.id] = { I: c.i, J: c.j, file, status: c.s.status, source: c.s.file, source_sha256: c.sha, model: c.s.model, prompt_version: c.s.prompt_version,
          ...(useZ6 ? { hires_source: hiresFiles.has(c.id) ? `stitched-2k/base/${c.id}.webp` : null } : {}),
          tone: m.tone, seams: Object.fromEntries(Object.entries(m.seams).map(([k, v]) => [k, { cost: v.cost }])), inputs: m.inputs, core_raw_sha256: core };
      }
    }));
    log(`base layer${useZ6 ? " (z6 1792px)" : ""}: ${frames.length} frames, ${computed} stitched, ${frames.length - computed} from the cache, ${written} cores written${useZ6 ? `, ${hiresFiles.size} upscaled` : ""}`);
    return frames.length ? {
      step_cells: BASE_STEP, metres_per_px: outMpp, core_px: outCorePx, origin_canvas_px: [r.ox, r.oy], span_canvas_px: BASE_STEP * CELL_PX,
      placement: `core of base cell (I, J) covers canvas px x in [ox + 7168 I, ox + 7168 (I + 1)), y in [oy + 7168 J, oy + 7168 (J + 1)); 1 core px = ${useZ6 ? "4 x 4" : "8 x 8"} canvas px`,
      rect_cells: { i: [r.i0, r.i1], j: [r.j0, r.j1] }, cells,
    } : null;
  } finally {
    canvas.close();
  }
}

function hiresAuthoritative(T) {
  const objectsPath = path.join(T, "objects.json");
  if (!fs.existsSync(objectsPath)) return true;
  const statePath = path.join(path.dirname(T), ".sourcesync.json");
  try {
    const syncState = JSON.parse(fs.readFileSync(statePath, "utf8"));
    if (Array.isArray(syncState?.sets) && syncState.sets.includes("hires")) return true;
  } catch { /* fall through to objects.json check */ }
  try {
    const man = JSON.parse(fs.readFileSync(objectsPath, "utf8"));
    const objects = man?.objects || {};
    return !Object.keys(objects).some((k) => /^stitched-2k\/(?!base\/)/.test(k));
  } catch {
    return false;
  }
}

export async function stitchHires(T, cells, log = () => {}) {
  const dir = path.join(T, "stitched-2k");
  const idxPath = path.join(dir, "index.json");
  let prev = null;
  try { prev = JSON.parse(fs.readFileSync(idxPath, "utf8")); } catch {}
  if (!hiresAuthoritative(T)) {
    log("hires z9 index: skipped (hires set not pulled from bucket)");
    return prev;
  }
  const nextCells = {};
  let count = 0;
  for (const c of cells) {
    const rel = `${c.area}/${c.id}.webp`;
    const p = path.join(dir, rel);
    if (!fs.existsSync(p)) continue;
    const sha = sha256(fs.readFileSync(p));
    nextCells[c.id] = { i: c.i, j: c.j, area: c.area, file: rel, sha256: sha };
    count++;
  }
  if (!count) {
    if (fs.existsSync(idxPath)) {
      fs.rmSync(idxPath, { force: true });
      log("hires z9 index: removed stale stitched-2k/index.json (0 hires cells)");
    }
    return null;
  }
  if (
    prev &&
    prev.version === "stitched-2k-v1" &&
    prev.core_px === BASE_Z6_PX &&
    prev.metres_per_px === 0.125 &&
    JSON.stringify(prev.cells) === JSON.stringify(nextCells)
  ) {
    return prev;
  }
  const idx = {
    version: "stitched-2k-v1",
    updated: new Date().toISOString(),
    core_px: BASE_Z6_PX,
    metres_per_px: 0.125,
    cells: nextCells,
  };
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(idxPath, JSON.stringify(idx, null, 1) + "\n");
  log(`hires z9 index: ${count} cell(s) written to stitched-2k/index.json`);
  return idx;
}

/**
 * Encode a raw core to WebP unless the stored file is already this core: prev (the cell's
 * previous index entry, from the same code hash, which covers the encoder version) has the
 * same raw-pixel hash and the file exists. Returns true when it wrote the file.
 */
export async function writeCore(rgb, file, core, prev, size = CELL_PX) {
  if (prev && prev.core_raw_sha256 === core && fs.existsSync(file)) return false;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  await sharp(rgb, { raw: { width: size, height: size, channels: 3 } }).webp({ quality: 90 }).toFile(file);
  return true;
}

// ---------------- CLI ----------------
/** True when a prompt version already asks for the river colour (prompts/<v>.json "river_teal"). */
function riverAwarePrompt(version) {
  const f = path.join(path.dirname(fileURLToPath(import.meta.url)), "prompts", `${version}.json`);
  try { return JSON.parse(fs.readFileSync(f, "utf8")).river_teal === true; } catch { return false; }
}

/** Largest tint difference (colour levels) a reused water or open-sea result may have (#125). */
export const TINT_EPS = 0.02;

async function main() {
  const here = path.dirname(fileURLToPath(import.meta.url));
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(here, "..", "tiles-out"));
  const T = path.join(TILES_DIR, "tiles");
  const cov = JSON.parse(fs.readFileSync(path.join(T, "coverage.json"), "utf8"));
  const cellsDef = loadCells();
  const order = buildOrder(cellsDef);
  const t0 = Date.now();
  // incremental (#125): STITCH_CACHE is the step cache (default ../stitch-cache next to
  // TILES_DIR; "off" = none); FULL_STITCH=1 ignores it and the stored cores (and refills it)
  const full = ["1", "true"].includes(String(process.env.FULL_STITCH || "").toLowerCase());
  const cacheDir = process.env.STITCH_CACHE === "off" ? null : path.resolve(process.env.STITCH_CACHE || path.join(TILES_DIR, "..", "stitch-cache"));
  const tintEps = process.env.STITCH_TINT_EPS !== undefined && process.env.STITCH_TINT_EPS !== "" ? Number(process.env.STITCH_TINT_EPS) : TINT_EPS;
  const code = stitchCodeHash();
  const OUT = path.join(T, "stitched");
  let prev = null;
  try { prev = JSON.parse(fs.readFileSync(path.join(OUT, "index.json"), "utf8")); } catch { /* first stitch */ }
  // stored cores are only reused when they came from the same code and encoder
  const prevCells = !full && prev?.code === code ? prev : null;
  const cells = [];
  for (const c of order) {
    const s = cov.cells[c.id];
    if (!s?.file) continue;
    const f = path.join(T, s.file);
    if (!fs.existsSync(f)) continue;
    const sea = SEA_IDS.has(c.id) && String(s.model || "").startsWith("procedural-sea");
    const buf = fs.readFileSync(f);
    const riverRecolour = RIVER_IDS.has(c.id) && !sea && !riverAwarePrompt(s.prompt_version);
    cells.push({ ...c, sea, riverRecolour, buf, sha: sha256(buf), s });
  }
  // open sea with no stored tile (#137 the rest of the rectangle; #176 planned "outer" sea
  // cells not generated yet): drawn here, so the sea never has holes
  const listed = new Set(cells.map((c) => c.id));
  const planned = new Map(order.map((c) => [c.id, c]));
  for (const e of SEA.cells) {
    if (listed.has(e.id) || process.env.OPEN_SEA === "0") continue;
    const [i, j] = e.id.slice(1).split("_y").map(Number);
    // a planned cell keeps its own area and phase (#176 "outer"); "open-sea" is only for cells
    // outside every area
    const o = planned.get(e.id);
    cells.push({ id: e.id, i, j, area: o?.area ?? "open-sea", phase: o?.phase ?? null, sea: true, riverRecolour: false, buf: null, sha: null,
      s: { status: "done", file: null, model: SEA_MODEL, prompt_version: SEA_MODEL } });
  }
  const log = (m) => console.log(m);
  log(`${STITCH_VERSION}: ${cells.length} cells (${cells.filter((c) => c.sea).length} procedural sea, ${SEA_MODEL}); ${full ? "full stitch" : `incremental, cache ${cacheDir ?? "off"}, tint tolerance ${tintEps}`}`);
  const osmWater = process.env.OSM_WATER !== "0";
  let cache = new StepCache(cacheDir, { read: !full }), timings = {}, res;
  try {
    res = await stitchAll(cells, { log, osmWater, cache, timings, tintEps });
  } catch (e) {
    if (!(e instanceof CacheError)) throw e;
    log(`stitch cache unreadable (${e.message}); stitching everything`);
    cache = new StepCache(cacheDir, { read: false }); timings = {};
    res = await stitchAll(cells, { log, osmWater, cache, timings, tintEps });
  }
  const { canvas, meta } = res;
  try {
    // even green tone (#126, eventone.mjs): applied to the cores as they are written. It is not
    // part of the step cache: it depends on every green cell nearby, and the cores' own hashes
    // (core_raw_sha256) already decide what is re-encoded.
    let t = Date.now();
    const shifts = evenTone(cells, (c) => readCore(canvas, c.i, c.j));
    const finalCore = (c) => applyShifts(readCore(canvas, c.i, c.j), c.i, c.j, shifts);
    timings.tone = Date.now() - t;
    log(`${EVEN_TONE}: ${shifts.size} green cells shifted (${(timings.tone / 1000).toFixed(1)} s)`);

    t = Date.now();
    const index = {
      version: STITCH_VERSION, updated: new Date().toISOString(), format: "docs/stitched-tiles.md",
      core_px: CELL_PX, metres_per_px: 0.25, feather_px: F, sea_model: SEA_MODEL,
      placement: "core of cell (i, j) covers canvas px x in [896 i - 448, 896 i + 448), y in [896 j - 448, 896 j + 448)",
      attribution: "3D base data: Google. Image model: Google Gemini / xAI Grok Imagine. Open sea and OSM water: procedural. Water mask: © OpenStreetMap contributors, ODbL.",
      osm_water: osmWater ? OSM_WATER_MODEL : null,
      beach: osmWater ? BEACH_MODEL : null,
      even_tone: shifts.size ? EVEN_TONE : null,
      code, // hash of the stitch code, data and encoder (stitchcache.mjs); a change restitches everything
      cells: {},
    };
    const coreSha = new Map();
    let written = 0;
    for (const c of cells) index.cells[c.id] = null;
    if (process.env.STITCH_RAW_DIR) fs.mkdirSync(process.env.STITCH_RAW_DIR, { recursive: true });
    const writeConc = Math.max(1, Math.min(defaultThreads(), cells.length || 1));
    let writeIdx = 0;
    await Promise.all(Array.from({ length: writeConc }, async () => {
      while (writeIdx < cells.length) {
        const c = cells[writeIdx++];
        const rgb = finalCore(c), core = sha256(rgb);
        coreSha.set(c.id, core);
        if (process.env.STITCH_RAW_DIR) {
          await sharp(rgb, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).webp({ lossless: true, effort: 0 }).toFile(path.join(process.env.STITCH_RAW_DIR, `${c.id}.webp`));
        }
        const file = path.join(c.area, `${c.id}.webp`);
        if (await writeCore(rgb, path.join(OUT, file), core, prevCells?.cells?.[c.id])) written++;
        const m = meta[c.id];
        index.cells[c.id] = {
          i: c.i, j: c.j, area: c.area, file, status: c.s.status, source: c.s.file, source_sha256: c.sha,
          model: c.s.model, prompt_version: c.s.prompt_version, procedural_sea: c.sea, tone: m.tone, even_tone: shifts.get(`${c.i},${c.j}`)?.map((v) => +v.toFixed(1)), sea: m.sea ?? undefined, river: m.river ?? undefined, osm_water: m.osm_water ?? undefined,
          seams: Object.fromEntries(Object.entries(m.seams).map(([k, v]) => [k, { cost: v.cost, overlap_share: v.overlap_share, cut_every_16px: v.cut }])),
          inputs: m.inputs, core_raw_sha256: core,
        };
      }
    }));
    timings.cores = Date.now() - t;
    log(`cores: ${cells.length}, ${written} written, ${cells.length - written} unchanged (${(timings.cores / 1000).toFixed(1)} s)`);
    t = Date.now();
    index.base = await stitchBase(T, OUT, log, { cache, prev: prevCells?.base, force: full });
    await stitchHires(T, order, log);
    timings.base = Date.now() - t;

    // previews (1 m/px): per area, Phase 2, and a Phase 2 seam QA view; each only when one
    // of its cores (or seam paths) changed
    t = Date.now();
    const SCALE = 0.25;
    index.previews = {};
    let previews = 0;
    const write = async (list, file, opts = {}) => {
      if (!list.length) return;
      const h = sha256(JSON.stringify([code, file, list.map((c) => [c.id, coreSha.get(c.id)]), opts.seams ? list.map((c) => meta[c.id].seams) : null]));
      index.previews[file] = h;
      if (prevCells?.previews?.[file] === h && fs.existsSync(path.join(T, file))) return;
      const m = await coreMosaic(list.map((c) => ({ ...c, getRgb: () => finalCore(c) })), SCALE, opts.seams ? { seams: list.flatMap((c) => seamPolylines(c.i, c.j, meta[c.id].seams)) } : {});
      // an area may have no stored tile yet (its folder is missing; #176 "outer", the slim branch)
      fs.mkdirSync(path.dirname(path.join(T, file)), { recursive: true });
      await m.img.jpeg({ quality: 85 }).toFile(path.join(T, file));
      previews++;
      log(`wrote ${file} (${m.width}x${m.height})`);
    };
    for (const a of cellsDef.areas) await write(cells.filter((c) => c.area === a.key), path.join(a.key, "preview.jpg"));
    const p2 = cells.filter((c) => c.phase === 2);
    await write(p2, "phase2-preview.jpg");
    await write(p2, path.join("stitched", "phase2-seams.jpg"), { seams: true });
    timings.previews = Date.now() - t;

    // a run that changes nothing leaves index.json as it was
    const same = prev && JSON.stringify({ ...prev, updated: null }) === JSON.stringify({ ...JSON.parse(JSON.stringify(index)), updated: null });
    if (same) index.updated = prev.updated;
    fs.writeFileSync(path.join(OUT, "index.json"), JSON.stringify(index, null, 1) + "\n");
    const pruned = cache.prune();
    const total = (Date.now() - t0) / 1000;
    log(`stitched ${cells.length} cells in ${total.toFixed(0)} s (${Object.entries(timings).map(([k, v]) => `${k} ${(v / 1000).toFixed(1)} s`).join(", ")}); cache: ${cache.hits} hits, ${cache.misses} misses, ${pruned} stale files pruned`);
    // for the workflow: save a new cache entry only when this run stored or dropped something
    if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, `cache_changed=${cache.puts > 0 || pruned > 0}\n`);
    if (process.env.GITHUB_STEP_SUMMARY) {
      const st = res.stats;
      fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, [
        `### Stitch (${full ? "full" : "incremental"}, ${total.toFixed(0)} s)`, "",
        "| Step | Recomputed | From the cache |", "|---|---:|---:|",
        `| model frames | ${res.placed} | ${res.modelCount - res.placed} |`,
        `| OSM water composites | ${st.water[1]} | ${st.water[0]} |`,
        `| open sea, far | ${st.open[1]} | ${st.open[0]} |`,
        `| open sea, blended | ${st.blend[1]} | ${st.blend[0]} |`,
        `| cores encoded | ${written} | ${cells.length - written} unchanged |`,
        `| previews | ${previews} | ${Object.keys(index.previews).length - previews} unchanged |`, "",
        `Time per step: ${Object.entries(timings).map(([k, v]) => `${k} ${(v / 1000).toFixed(1)} s`).join(", ")}.`, ""].join("\n"));
    }
  } finally {
    canvas.close();
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
