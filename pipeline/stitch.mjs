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
//
//   node stitch.mjs            reads TILES_DIR/tiles (coverage.json + tiles), writes
//                              TILES_DIR/tiles/stitched/ and the previews
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX, FRAME_PX, FEATHER_PX, cellId } from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { baseOrder, baseRect, BASE_STEP, BASE_MPP } from "./base.mjs";
import { seaRegions } from "./seapool.mjs";
import { SEA, SEA_IDS, SEA_MODEL, drawSea, drawSeaRegion } from "./sea.mjs";
import { RIVER_IDS, RIVER_RECOLOUR, recolourRiver } from "./river.mjs";
import { OSM_WATER_MODEL, isWater, isSurf, classifyCore, cellWater, compositeWater, fitWaterTints } from "./water.mjs";

export const STITCH_VERSION = "stitch-v2";
const W = FRAME_PX, HALF = (FRAME_PX - CELL_PX) / 2, K = FRAME_PX - CELL_PX; // 1024, 64, 128
const F = FEATHER_PX; // 14
const B = 32, NB = W / B; // tone blocks
const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);

// ---------------- sparse canvas (global px, 128 px blocks) ----------------
const CB = 128;
export class Canvas {
  constructor() { this.blocks = new Map(); }
  _blk(bx, by, create) {
    const key = `${bx},${by}`;
    let b = this.blocks.get(key);
    if (!b && create) { b = { rgb: new Uint8Array(CB * CB * 3), m: new Uint8Array(CB * CB) }; this.blocks.set(key, b); }
    return b;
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

/**
 * Tone-match frame `px` to canvas pixels `c` where `filled`. Returns { px, stats }.
 * gain is clamped to [0.85, 1.18]; the correction fades out by a cosine over FALL_PX
 * from the nearest overlap block.
 */
export function toneMatchField(px, c, filled, { FALL_PX = 768 } = {}) {
  const known = new Array(NB * NB).fill(false);
  const sums = Array.from({ length: NB * NB }, () => ({ n: 0, a: [0, 0, 0], aa: [0, 0, 0], b: [0, 0, 0], bb: [0, 0, 0] }));
  for (let by = 0; by < NB; by++) for (let bx = 0; bx < NB; bx++) {
    const s = sums[by * NB + bx];
    for (let y = by * B; y < by * B + B; y += 2) for (let x = bx * B; x < bx * B + B; x += 2) {
      const p = y * W + x; if (!filled[p]) continue;
      s.n++;
      for (let ch = 0; ch < 3; ch++) { const a = px[p * 3 + ch], b = c[p * 3 + ch]; s.a[ch] += a; s.aa[ch] += a * a; s.b[ch] += b; s.bb[ch] += b * b; }
    }
    known[by * NB + bx] = s.n >= (B * B) / 4 / 2; // at least half the block in the overlap
  }
  if (!known.some(Boolean)) return { px, stats: null };
  const gain = [0, 1, 2].map(() => new Float64Array(NB * NB).fill(1)), off = [0, 1, 2].map(() => new Float64Array(NB * NB));
  for (let by = 0; by < NB; by++) for (let bx = 0; bx < NB; bx++) {
    const k = by * NB + bx; if (!known[k]) continue;
    // pool moments over the 3 x 3 known neighbourhood (96 px windows)
    const t = { n: 0, a: [0, 0, 0], aa: [0, 0, 0], b: [0, 0, 0], bb: [0, 0, 0] };
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      const X = bx + dx, Y = by + dy; if (X < 0 || Y < 0 || X >= NB || Y >= NB || !known[Y * NB + X]) continue;
      const s = sums[Y * NB + X]; t.n += s.n;
      for (let ch = 0; ch < 3; ch++) { t.a[ch] += s.a[ch]; t.aa[ch] += s.aa[ch]; t.b[ch] += s.b[ch]; t.bb[ch] += s.bb[ch]; }
    }
    for (let ch = 0; ch < 3; ch++) {
      const ma = t.a[ch] / t.n, mb = t.b[ch] / t.n;
      const sa = Math.sqrt(Math.max(0, t.aa[ch] / t.n - ma * ma)), sb = Math.sqrt(Math.max(0, t.bb[ch] / t.n - mb * mb));
      const g = sa > 6 ? clamp(sb / sa, 0.85, 1.18) : 1;
      gain[ch][k] = g; off[ch][k] = mb - g * ma;
    }
  }
  const G = gain.map((f) => fillField(f, known)), O = off.map((f) => fillField(f, known));
  // fade: distance (px) from the nearest known block
  const dist = new Float64Array(NB * NB).fill(Infinity);
  for (let k = 0; k < NB * NB; k++) if (known[k]) {
    const kx = k % NB, ky = Math.floor(k / NB);
    for (let q = 0; q < NB * NB; q++) { const d = Math.hypot((q % NB) - kx, Math.floor(q / NB) - ky) * B; if (d < dist[q]) dist[q] = d; }
  }
  const A = Float64Array.from(dist, (d) => (d >= FALL_PX ? 0 : 0.5 * (1 + Math.cos((Math.PI * d) / FALL_PX))));
  const out = new Uint8Array(px.length);
  let sumAbs = 0;
  for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) {
    const a = sampleField(A, x, y), p = (y * W + x) * 3;
    for (let ch = 0; ch < 3; ch++) {
      const v = px[p + ch], t = sampleField(G[ch], x, y) * v + sampleField(O[ch], x, y);
      const r = v + a * (t - v);
      sumAbs += Math.abs(r - v);
      out[p + ch] = r < 0 ? 0 : r > 255 ? 255 : Math.round(r);
    }
  }
  return { px: out, stats: { known_blocks: known.filter(Boolean).length, mean_abs_change: +(sumAbs / (W * W * 3)).toFixed(2) } };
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
  const map = SIDES[side];
  let any = 0;
  for (let p = 0; p < W; p += 8) for (let k = 0; k < K; k += 8) { const [x, y] = map(p, k); any += filled[y * W + x]; }
  if (!any) return null;
  // per-pixel difference in the strip
  const D = new Float32Array(W * K);
  for (let p = 0; p < W; p++) for (let k = 0; k < K; k++) {
    const [x, y] = map(p, k), q = y * W + x;
    if (!filled[q]) { D[p * K + k] = 40; continue; }
    const d = (Math.abs(T[q * 3] - C[q * 3]) + Math.abs(T[q * 3 + 1] - C[q * 3 + 1]) + Math.abs(T[q * 3 + 2] - C[q * 3 + 2])) / 3;
    D[p * K + k] = d + 0.5 * Math.abs(gradMag(LT, x, y) - gradMag(LC, x, y));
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
    const [x, y] = map(p, cut[p]);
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
export function placeTile(canvas, i, j, px, { tone = true } = {}) {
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
    const map = SIDES[side];
    for (let p = 0; p < W; p++) for (let k = 0; k < K; k++) {
      const w = clamp((k - s.cut[p] + F) / (2 * F), 0, 1);
      const [x, y] = map(p, k), q = y * W + x;
      if (w < wT[q]) wT[q] = w;
    }
    // path every 16 px, for the index and the seam QA view
    // path every 16 px (null where it does not cross the canvas), for the index and the seam QA view
    if (s.cost !== null) seams[side] = { cost: s.cost, overlap_share: s.overlap_share,
      cut: Array.from({ length: W / 16 + 1 }, (_, n) => { const p = Math.min(W - 1, n * 16); return s.real[p] ? s.cut[p] : null; }) };
  }
  const dU = distToUnfilled(filled, 2 * F);
  const out = new Uint8Array(W * W * 3);
  for (let q = 0; q < W * W; q++) {
    const cw = filled[q] ? (1 - wT[q]) * (dU[q] / (2 * F)) : 0;
    for (let ch = 0; ch < 3; ch++) out[q * 3 + ch] = Math.round(T[q * 3 + ch] * (1 - cw) + C[q * 3 + ch] * cw);
  }
  canvas.write(x0, y0, W, W, out);
  return { tone: toneStats, seams };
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
  const S = 64; // field cell size, canvas px
  const xs = seaCells.map((c) => c.i), ys = seaCells.map((c) => c.j);
  const gx0 = Math.floor(((Math.min(...xs) - 1) * CELL_PX) / S), gy0 = Math.floor(((Math.min(...ys) - 1) * CELL_PX) / S);
  const GW = Math.ceil(((Math.max(...xs) - Math.min(...xs) + 2) * CELL_PX) / S) + 1, GH = Math.ceil(((Math.max(...ys) - Math.min(...ys) + 2) * CELL_PX) / S) + 1;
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
          const w = (dx ? 1 : 2) * (dy ? 1 : 2); s2 += w * a[Y * GW + X]; n += w;
        }
        b[y * GW + x] = s2 / n;
      }
      a = b;
    }
    return a;
  });
  return (X, Y) => {
    const u = clamp(X / S - gx0 - 0.5, 0, GW - 1.001), v = clamp(Y / S - gy0 - 0.5, 0, GH - 1.001);
    const x0 = Math.floor(u), y0 = Math.floor(v), fx = u - x0, fy = v - y0, k = y0 * GW + x0;
    const x1 = Math.min(GW - 1, x0 + 1) - x0, y1 = (Math.min(GH - 1, y0 + 1) - y0) * GW;
    return fields.map((f) => (f[k] * (1 - fx) + f[k + x1] * fx) * (1 - fy) + (f[k + y1] * (1 - fx) + f[k + y1 + x1] * fx) * fy);
  };
}

// ---------------- whole set ----------------
/**
 * Stitch cells [{ id, i, j, buf (stored tile), sea }] in the given order; model cells
 * first, then procedural sea cells. Returns { canvas, meta }.
 */
export async function stitchAll(cells, { log = () => {}, osmWater = true } = {}) {
  const canvas = new Canvas();
  const meta = {};
  const model = cells.filter((c) => !c.sea), sea = cells.filter((c) => c.sea);
  // a model frame reaches 64 px past its core, a sea blend window 256 px: only the 8
  // neighbours of a sea cell can put model pixels into its window
  const modelIds = new Set(model.map((c) => `${c.i},${c.j}`));
  const nextToModel = (c) => [-1, 0, 1].some((di) => [-1, 0, 1].some((dj) => modelIds.has(`${c.i + di},${c.j + dj}`)));
  for (const c of model) {
    const raw = await sharp(c.buf).removeAlpha().resize(W, W, { fit: "fill" }).raw().toBuffer();
    let px = new Uint8Array(raw.buffer, raw.byteOffset, raw.length), river = null;
    // river cells drawn before the river prompt: recolour their river water (river.mjs)
    if (c.riverRecolour) {
      const r = recolourRiver(c.i, c.j, px);
      if (r) { px = r.px; river = { recolour: RIVER_RECOLOUR, changed_share: r.changed_share }; }
    }
    meta[c.id] = placeTile(canvas, c.i, c.j, px);
    if (river) meta[c.id].river = river;
    log(`${c.id}: tone ${meta[c.id].tone ? meta[c.id].tone.mean_abs_change : "-"}, seams ${Object.entries(meta[c.id].seams).map(([s, v]) => `${s} ${v.cost}`).join(", ") || "-"}`);
  }
  // water from OSM (#138, water.mjs): procedural water over the OSM water of model cells
  let tint = null;
  if (osmWater) {
    // model cells, and the open-sea cells too: their cores already hold the margins of the
    // model frames around them, which must become the same procedural water before the
    // open sea is blended over them
    const wetModel = model.filter((c) => cellWater(c.i, c.j));
    // open-sea cells next to a model cell hold the margins of its frame (cells with no
    // model neighbour hold only procedural water already)
    const wet = [...wetModel, ...sea.filter((c) => nextToModel(c))];
    const t = fitWaterTints(canvas, wetModel, [...wetModel, ...sea]);
    tint = t.seaTint;
    const classes = new Map(wet.map((c) => [c.id, classifyCore(canvas, c.i, c.j)]));
    for (const c of wet) {
      const r = compositeWater(canvas, c.i, c.j, { classes, cellIdOf: cellId, seaTint: t.seaTint, riverTint: t.riverTint });
      if (r && !c.sea) { meta[c.id].osm_water = r; log(`${c.id}: ${OSM_WATER_MODEL}, OSM water ${r.osm_water_share}, replaced ${r.replaced_share}`); }
    }
  }
  // fitted on the sea cells next to model-drawn ones (only those see model water)
  if (!tint && sea.some(nextToModel)) tint = fitSeaTint(canvas, sea.filter(nextToModel));
  // far offshore (no model-drawn neighbour, #137): everything around is the same
  // procedural sea with the same tint, so the core is simply drawn (in parallel), with no
  // blend window; the others are blended as before
  const far = sea.filter((c) => !nextToModel(c));
  const farPx = await seaRegions(far.map((c) => ({ X0: c.i * CELL_PX - CELL_PX / 2, Y0: c.j * CELL_PX - CELL_PX / 2, w: CELL_PX, h: CELL_PX })));
  const farById = new Map(far.map((c, k) => [c.id, farPx[k]]));
  for (const c of sea) {
    const r = farById.has(c.id) ? drawSeaCore(canvas, c.i, c.j, tint, farById.get(c.id)) : placeSea(canvas, c.i, c.j, tint);
    meta[c.id] = { tone: null, seams: {}, sea: r };
    meta[c.id].sea.tint_at_centre = tint ? tint(c.i * CELL_PX, c.j * CELL_PX).map((v) => +v.toFixed(1)) : null;
    log(`${c.id}: procedural sea, tint ${meta[c.id].sea.tint_at_centre}, blended ${meta[c.id].sea.blended_px} px`);
  }
  return { canvas, meta };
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
export function placeSea(canvas, i, j, tint) {
  const S = W + 2 * SEA_MARGIN;
  const [fx, fy] = frameOrigin(i, j), x0 = fx - SEA_MARGIN, y0 = fy - SEA_MARGIN;
  const { rgb: C, filled } = canvas.read(x0, y0, S, S);
  const T = drawSeaRegion(x0, y0, S, S, { tint });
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
    for (let ch = 0; ch < 3; ch++) out[q * 3 + ch] = Math.round(T[q * 3 + ch] * ws + C[q * 3 + ch] * (1 - ws));
  }
  // pixels outside the frame are only written where the canvas already had content
  const mask = new Uint8Array(S * S);
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const inFrame = x >= SEA_MARGIN && y >= SEA_MARGIN && x < SEA_MARGIN + W && y < SEA_MARGIN + W;
    mask[y * S + x] = inFrame || filled[y * S + x] ? 1 : 0;
  }
  canvas.write(x0, y0, S, S, out, mask);
  return { blended_px: blended };
}

/** Procedural sea straight into the core of cell (i, j) (cells with no model-drawn neighbour). */
export function drawSeaCore(canvas, i, j, tint, pre = null) {
  const x0 = i * CELL_PX - CELL_PX / 2, y0 = j * CELL_PX - CELL_PX / 2;
  let px;
  if (!pre) px = drawSeaRegion(x0, y0, CELL_PX, CELL_PX, { tint });
  else {
    // the worker's untinted floats + the tint, exactly as drawSeaRegion computes it
    px = Buffer.alloc(CELL_PX * CELL_PX * 3);
    for (let y = 0; y < CELL_PX; y++) for (let x = 0; x < CELL_PX; x++) {
      const q = y * CELL_PX + x, t = tint ? tint(x0 + x, y0 + y) : null;
      for (let c = 0; c < 3; c++) { const v = pre.rgb[q * 3 + c] + (t ? t[c] * pre.keep[q] : 0); px[q * 3 + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v); }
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
  const is = cores.map((c) => c.i), js = cores.map((c) => c.j);
  const i0 = Math.min(...is), j0 = Math.min(...js), i1 = Math.max(...is), j1 = Math.max(...js);
  const cp = Math.round(CELL_PX * scale);
  const width = (i1 - i0 + 1) * cp, height = (j1 - j0 + 1) * cp;
  const comps = [];
  for (const c of cores) {
    comps.push({ input: await sharp(c.rgb, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).resize(cp, cp, { kernel: "lanczos3" }).png().toBuffer(),
      left: (c.i - i0) * cp, top: (c.j - j0) * cp });
  }
  if (seams) {
    // seam paths: canvas-global polylines, converted to mosaic px
    const ox = (i0 * CELL_PX - CELL_PX / 2), oy = (j0 * CELL_PX - CELL_PX / 2);
    const lines = seams.map((pts) => `<polyline fill="none" stroke="#ff2d55" stroke-width="1.5" points="${pts.map(([X, Y]) => `${((X - ox) * scale).toFixed(1)},${((Y - oy) * scale).toFixed(1)}`).join(" ")}"/>`);
    comps.push({ input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">${lines.join("")}</svg>`), left: 0, top: 0 });
  }
  const bg = { r: background[0], g: background[1], b: background[2] };
  return { img: sharp({ create: { width, height, channels: 3, background: bg } }).composite(comps), width, height, i0, j0 };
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
export async function stitchBase(T, OUT, log = () => {}) {
  const p = path.join(T, "base", "index.json");
  if (!fs.existsSync(p)) return null;
  const st = JSON.parse(fs.readFileSync(p, "utf8"));
  const r = baseRect();
  const canvas = new Canvas(), cells = {};
  fs.mkdirSync(path.join(OUT, "base"), { recursive: true });
  const placed = [];
  for (const c of baseOrder(r)) {
    const s = st.cells?.[c.id];
    if (!s?.file || !["done", "flagged"].includes(s.status)) continue;
    const f = path.join(T, s.file);
    if (!fs.existsSync(f)) continue;
    const buf = fs.readFileSync(f);
    const raw = await sharp(buf).removeAlpha().resize(W, W, { fit: "fill" }).raw().toBuffer();
    const m = placeTile(canvas, c.i, c.j, new Uint8Array(raw.buffer, raw.byteOffset, raw.length));
    placed.push({ c, s, sha: crypto.createHash("sha256").update(buf).digest("hex"), m });
  }
  for (const { c, s, sha, m } of placed) {
    const file = path.join("base", `${c.id}.webp`);
    await sharp(readCore(canvas, c.i, c.j), { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).webp({ quality: 90 }).toFile(path.join(OUT, file));
    cells[c.id] = { I: c.i, J: c.j, file, status: s.status, source: s.file, source_sha256: sha, model: s.model, prompt_version: s.prompt_version,
      tone: m.tone, seams: Object.fromEntries(Object.entries(m.seams).map(([k, v]) => [k, { cost: v.cost }])) };
  }
  log(`base layer: ${placed.length} frames stitched`);
  return placed.length ? {
    step_cells: BASE_STEP, metres_per_px: BASE_MPP, core_px: CELL_PX, origin_canvas_px: [r.ox, r.oy], span_canvas_px: BASE_STEP * CELL_PX,
    placement: "core of base cell (I, J) covers canvas px x in [ox + 7168 I, ox + 7168 (I + 1)), y in [oy + 7168 J, oy + 7168 (J + 1)); 1 core px = 8 x 8 canvas px",
    rect_cells: { i: [r.i0, r.i1], j: [r.j0, r.j1] }, cells,
  } : null;
}

// ---------------- CLI ----------------
/** True when a prompt version already asks for the river colour (prompts/<v>.json "river_teal"). */
function riverAwarePrompt(version) {
  const f = path.join(path.dirname(fileURLToPath(import.meta.url)), "prompts", `${version}.json`);
  try { return JSON.parse(fs.readFileSync(f, "utf8")).river_teal === true; } catch { return false; }
}

async function main() {
  const here = path.dirname(fileURLToPath(import.meta.url));
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(here, "..", "tiles-out"));
  const T = path.join(TILES_DIR, "tiles");
  const cov = JSON.parse(fs.readFileSync(path.join(T, "coverage.json"), "utf8"));
  const cellsDef = loadCells();
  const order = buildOrder(cellsDef);
  const t0 = Date.now();
  const cells = [];
  for (const c of order) {
    const s = cov.cells[c.id];
    if (!s?.file) continue;
    const f = path.join(T, s.file);
    if (!fs.existsSync(f)) continue;
    const sea = SEA_IDS.has(c.id) && String(s.model || "").startsWith("procedural-sea");
    const buf = fs.readFileSync(f);
    const riverRecolour = RIVER_IDS.has(c.id) && !sea && !riverAwarePrompt(s.prompt_version);
    cells.push({ ...c, sea, riverRecolour, buf, sha: crypto.createHash("sha256").update(buf).digest("hex"), s });
  }
  // open sea in the rest of the coverage rectangle (#137, sea.json area "open-sea"): no
  // stored tile, drawn here
  const listed = new Set(cells.map((c) => c.id));
  for (const e of SEA.cells) {
    if (e.area !== "open-sea" || listed.has(e.id) || process.env.OPEN_SEA === "0") continue;
    const [i, j] = e.id.slice(1).split("_y").map(Number);
    cells.push({ id: e.id, i, j, area: "open-sea", phase: null, sea: true, riverRecolour: false, buf: null, sha: null,
      s: { status: "done", file: null, model: SEA_MODEL, prompt_version: SEA_MODEL } });
  }
  const log = (m) => console.log(m);
  log(`${STITCH_VERSION}: ${cells.length} cells (${cells.filter((c) => c.sea).length} procedural sea, ${SEA_MODEL})`);
  const { canvas, meta } = await stitchAll(cells, { log, osmWater: process.env.OSM_WATER !== "0" });

  const OUT = path.join(T, "stitched");
  const index = {
    version: STITCH_VERSION, updated: new Date().toISOString(), format: "docs/stitched-tiles.md",
    core_px: CELL_PX, metres_per_px: 0.25, feather_px: F, sea_model: SEA_MODEL,
    placement: "core of cell (i, j) covers canvas px x in [896 i - 448, 896 i + 448), y in [896 j - 448, 896 j + 448)",
    attribution: "3D base data: Google. Image model: xAI Grok Imagine. Open sea and OSM water: procedural. Water mask: © OpenStreetMap contributors, ODbL.",
    osm_water: process.env.OSM_WATER !== "0" ? OSM_WATER_MODEL : null,
    cells: {},
  };
  const cores = [];
  for (const c of cells) {
    const rgb = readCore(canvas, c.i, c.j);
    const file = path.join(c.area, `${c.id}.webp`);
    fs.mkdirSync(path.join(OUT, c.area), { recursive: true });
    await sharp(rgb, { raw: { width: CELL_PX, height: CELL_PX, channels: 3 } }).webp({ quality: 90 }).toFile(path.join(OUT, file));
    cores.push({ i: c.i, j: c.j, area: c.area, phase: c.phase, id: c.id, rgb });
    const m = meta[c.id];
    index.cells[c.id] = {
      i: c.i, j: c.j, area: c.area, file, status: c.s.status, source: c.s.file, source_sha256: c.sha,
      model: c.s.model, prompt_version: c.s.prompt_version, procedural_sea: c.sea, tone: m.tone, sea: m.sea ?? undefined, river: m.river ?? undefined, osm_water: m.osm_water ?? undefined,
      seams: Object.fromEntries(Object.entries(m.seams).map(([k, v]) => [k, { cost: v.cost, overlap_share: v.overlap_share, cut_every_16px: v.cut }])),
    };
  }
  index.base = await stitchBase(T, OUT, log);
  fs.writeFileSync(path.join(OUT, "index.json"), JSON.stringify(index, null, 1) + "\n");

  // previews (1 m/px): per area, Phase 2, and a Phase 2 seam QA view
  const SCALE = 0.25;
  const write = async (list, file, opts) => {
    if (!list.length) return;
    const m = await coreMosaic(list, SCALE, opts);
    await m.img.jpeg({ quality: 85 }).toFile(path.join(T, file));
    log(`wrote ${file} (${m.width}x${m.height})`);
  };
  for (const a of cellsDef.areas) await write(cores.filter((c) => c.area === a.key), path.join(a.key, "preview.jpg"));
  const p2 = cores.filter((c) => c.phase === 2);
  await write(p2, "phase2-preview.jpg");
  await write(p2, path.join("stitched", "phase2-seams.jpg"), { seams: p2.flatMap((c) => seamPolylines(c.i, c.j, meta[c.id].seams)) });
  log(`stitched ${cells.length} cells in ${((Date.now() - t0) / 1000).toFixed(0)} s`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
