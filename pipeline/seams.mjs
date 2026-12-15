// In-job seam numbers (#34/#35), on stylized pixels only. generate.mjs uses them to score
// candidates while the job runs (the `seam` check of ADR-003 section 5):
//  - toneMatch: per-channel mean/std match of a new frame to its finished neighbours,
//    measured in the shared overlap and faded out toward the frame centre (v0);
//  - overlapMad: difference in the overlaps.
// The stored tile keeps this v0 tone match. The canonical, seam-resolved output is built
// from the stored tiles by stitch.mjs (low-frequency tone field, minimum-cost seam,
// 14 px feather).
import { CELL_PX, FRAME_PX } from "./grid.mjs";

const W = FRAME_PX;
const HALF_OVERLAP = (FRAME_PX - CELL_PX) / 2; // 64

/** Overlap of our frame with neighbour (di, dj): our x/y ranges; neighbour px = ours - d*CELL_PX. */
export function overlapRect(di, dj) {
  return {
    x0: Math.max(0, di * CELL_PX), x1: Math.min(W, W + di * CELL_PX),
    y0: Math.max(0, dj * CELL_PX), y1: Math.min(W, W + dj * CELL_PX),
  };
}

function stats(px, nb) {
  // per channel: sums over the overlap for our frame (a) and the neighbour (b)
  const s = { n: 0, a: [0, 0, 0], aa: [0, 0, 0], b: [0, 0, 0], bb: [0, 0, 0] };
  const r = overlapRect(nb.di, nb.dj);
  const ox = nb.di * CELL_PX, oy = nb.dj * CELL_PX;
  for (let y = r.y0; y < r.y1; y += 2) {
    for (let x = r.x0; x < r.x1; x += 2) {
      const k = (y * W + x) * 3, kn = ((y - oy) * W + (x - ox)) * 3;
      s.n++;
      for (let c = 0; c < 3; c++) {
        const a = px[k + c], b = nb.px[kn + c];
        s.a[c] += a; s.aa[c] += a * a; s.b[c] += b; s.bb[c] += b * b;
      }
    }
  }
  return s;
}

/**
 * Mean absolute difference (0-255) between our frame and finished neighbours in the overlaps.
 * block = 1 compares pixels; that includes every redrawn line and car, which no tone match
 * can fix. block = 32 compares 32 x 32 px block means (8 m): the tone difference a viewer
 * sees as a seam. The seam check uses the block value.
 */
export function overlapMad(px, neighbours, block = 1) {
  let sum = 0, n = 0;
  for (const nb of neighbours) {
    const r = overlapRect(nb.di, nb.dj);
    const ox = nb.di * CELL_PX, oy = nb.dj * CELL_PX;
    const step = block === 1 ? 2 : block;
    for (let by = r.y0; by + (block === 1 ? 1 : block) <= r.y1; by += step) {
      for (let bx = r.x0; bx + (block === 1 ? 1 : block) <= r.x1; bx += step) {
        const a = [0, 0, 0], b = [0, 0, 0];
        const bs = block === 1 ? 1 : block;
        for (let y = by; y < by + bs; y++) for (let x = bx; x < bx + bs; x++) {
          const k = (y * W + x) * 3, kn = ((y - oy) * W + (x - ox)) * 3;
          for (let c = 0; c < 3; c++) { a[c] += px[k + c]; b[c] += nb.px[kn + c]; }
        }
        for (let c = 0; c < 3; c++) sum += Math.abs(a[c] - b[c]) / (bs * bs);
        n += 3;
      }
    }
  }
  return n ? sum / n : null;
}

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

// Limits for a corner overlap, which is only 128 x 128 px: a dark tree against a bright roof there fitted gains of 1.6
// and offsets above 100, which smeared the corner orange (#149, x-14_y-6). A gap that large in a corner is content, not tone;
// side overlaps (128 x 1024 px) keep the wider limits.
export const MIN_TONE_GAIN = 0.8, MAX_TONE_SHIFT = 32;
export const TONE_VERSION = "tone-v2";

const median = (arr) => {
  const s = [...arr].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : 0.5 * (s[m - 1] + s[m]);
};

/**
 * Tone-match frame `px` (raw RGB, 1024x1024) to finished neighbours [{di, dj, px}].
 * Each neighbour gets its own linear correction per channel (gain, offset), fully applied
 * within the 128 px next to the shared edge and faded by a cosine to 512 px; where side
 * neighbours exist, the remaining interior weight (1 - wsum) blends toward the median side
 * correction rather than raw pixels so the frame centre never forms a dark/bright bullseye (#282).
 */
export function toneMatch(px, neighbours) {
  if (!neighbours.length) return { px, corrections: [] };
  const corr = neighbours.map((nb) => {
    const s = stats(px, nb);
    const g = [], o = [];
    for (let c = 0; c < 3; c++) {
      const ma = s.a[c] / s.n, mb = s.b[c] / s.n;
      const sa = Math.sqrt(Math.max(1, s.aa[c] / s.n - ma * ma)), sb = Math.sqrt(Math.max(1, s.bb[c] / s.n - mb * mb));
      const corner = nb.di !== 0 && nb.dj !== 0, lo = corner ? MIN_TONE_GAIN : 0.6, hi = corner ? 1 / MIN_TONE_GAIN : 1.6;
      const gain = clamp(sb / sa, lo, hi);
      const to = corner ? ma + clamp(mb - ma, -MAX_TONE_SHIFT, MAX_TONE_SHIFT) : mb;
      g.push(gain); o.push(to - gain * ma);
    }
    return { di: nb.di, dj: nb.dj, gain: g, offset: o };
  });
  const sides = corr.filter((c) => c.di === 0 || c.dj === 0);
  const hasSides = sides.length > 0;
  const centerG = hasSides ? [0, 1, 2].map((c) => median(sides.map((s) => s.gain[c]))) : [1, 1, 1];
  const centerO = hasSides ? [0, 1, 2].map((c) => median(sides.map((s) => s.offset[c]))) : [0, 0, 0];
  const full = 2 * HALF_OVERLAP, zero = W / 2;
  const fallLut = new Float64Array(zero + 1);
  for (let d = 0; d <= zero; d++) {
    fallLut[d] = d <= full ? 1 : d >= zero ? 0 : 0.5 * (1 + Math.cos((Math.PI * (d - full)) / (zero - full)));
  }
  const cg0 = centerG[0], cg1 = centerG[1], cg2 = centerG[2];
  const co0 = centerO[0], co1 = centerO[1], co2 = centerO[2];
  const nCorr = corr.length;
  const out = Buffer.alloc(px.length);
  for (let y = 0; y < W; y++) {
    for (let x = 0; x < W; x++) {
      const k = (y * W + x) * 3;
      const p0 = px[k], p1 = px[k + 1], p2 = px[k + 2];
      let wsum = 0, a0 = 0, a1 = 0, a2 = 0;
      for (let q = 0; q < nCorr; q++) {
        const cr = corr[q];
        // distance into the frame from the edge(s) shared with this neighbour
        const dx = cr.di < 0 ? x : cr.di > 0 ? W - 1 - x : -1;
        const dy = cr.dj < 0 ? y : cr.dj > 0 ? W - 1 - y : -1;
        const d = dx > dy ? dx : dy;
        const w = d <= full ? 1 : d >= zero ? 0 : fallLut[d];
        if (!w) continue;
        wsum += w;
        a0 += w * (cr.gain[0] * p0 + cr.offset[0]);
        a1 += w * (cr.gain[1] * p1 + cr.offset[1]);
        a2 += w * (cr.gain[2] * p2 + cr.offset[2]);
      }
      if (wsum === 0) {
        const r0 = hasSides ? cg0 * p0 + co0 : p0;
        const r1 = hasSides ? cg1 * p1 + co1 : p1;
        const r2 = hasSides ? cg2 * p2 + co2 : p2;
        out[k] = r0 < 0 ? 0 : r0 > 255 ? 255 : Math.round(r0);
        out[k + 1] = r1 < 0 ? 0 : r1 > 255 ? 255 : Math.round(r1);
        out[k + 2] = r2 < 0 ? 0 : r2 > 255 ? 255 : Math.round(r2);
      } else if (wsum >= 1) {
        const r0 = a0 / wsum, r1 = a1 / wsum, r2 = a2 / wsum;
        out[k] = r0 < 0 ? 0 : r0 > 255 ? 255 : Math.round(r0);
        out[k + 1] = r1 < 0 ? 0 : r1 > 255 ? 255 : Math.round(r1);
        out[k + 2] = r2 < 0 ? 0 : r2 > 255 ? 255 : Math.round(r2);
      } else {
        const m = 1 - wsum;
        const r0 = a0 + m * (hasSides ? cg0 * p0 + co0 : p0);
        const r1 = a1 + m * (hasSides ? cg1 * p1 + co1 : p1);
        const r2 = a2 + m * (hasSides ? cg2 * p2 + co2 : p2);
        out[k] = r0 < 0 ? 0 : r0 > 255 ? 255 : Math.round(r0);
        out[k + 1] = r1 < 0 ? 0 : r1 > 255 ? 255 : Math.round(r1);
        out[k + 2] = r2 < 0 ? 0 : r2 > 255 ? 255 : Math.round(r2);
      }
    }
  }
  return { px: out, corrections: corr.map((c) => ({ ...c, gain: c.gain.map((v) => +v.toFixed(3)), offset: c.offset.map((v) => +v.toFixed(1)) })) };
}

/**
 * Neighbour context for conditioning (#126, ADR-003 open question): a FRAME_PX square,
 * neutral grey, with the finished neighbours' pixels copied into the parts of this frame
 * they overlap. Stylized output only (finished tiles), never a render.
 */
export function neighbourContext(neighbours, grey = 128) {
  const out = Buffer.alloc(W * W * 3, grey);
  for (const nb of neighbours) {
    const r = overlapRect(nb.di, nb.dj);
    const ox = nb.di * CELL_PX, oy = nb.dj * CELL_PX;
    for (let y = r.y0; y < r.y1; y++) for (let x = r.x0; x < r.x1; x++) {
      const k = (y * W + x) * 3, kn = ((y - oy) * W + (x - ox)) * 3;
      out[k] = nb.px[kn]; out[k + 1] = nb.px[kn + 1]; out[k + 2] = nb.px[kn + 2];
    }
  }
  return out;
}
