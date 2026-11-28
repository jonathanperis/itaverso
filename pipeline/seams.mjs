// v0 seam handling (toward #35), on stylized pixels only:
//  1. tone match: per-channel mean/std match of a new frame to its finished neighbours,
//     measured in the shared overlap and faded out toward the frame centre;
//  2. stitched preview: each frame keeps its 896 px core, and neighbours are feathered
//     14 px on each side of the core edge (a straight cut; the minimum-cost seam path
//     of #35 comes later).
import sharp from "sharp";
import { CELL_PX, FRAME_PX, FEATHER_PX } from "./grid.mjs";

const W = FRAME_PX;
const HALF_OVERLAP = (FRAME_PX - CELL_PX) / 2; // 64

/** Overlap of our frame with neighbour (di, dj): our x/y ranges; neighbour px = ours - d*CELL_PX. */
function overlapRect(di, dj) {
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

/**
 * Tone-match frame `px` (raw RGB, 1024x1024) to finished neighbours [{di, dj, px}].
 * Each neighbour gets its own linear correction per channel (gain, offset), fully applied
 * within the 128 px next to the shared edge and faded out by a cosine to zero at 512 px.
 */
export function toneMatch(px, neighbours) {
  if (!neighbours.length) return { px, corrections: [] };
  const corr = neighbours.map((nb) => {
    const s = stats(px, nb);
    const g = [], o = [];
    for (let c = 0; c < 3; c++) {
      const ma = s.a[c] / s.n, mb = s.b[c] / s.n;
      const sa = Math.sqrt(Math.max(1, s.aa[c] / s.n - ma * ma)), sb = Math.sqrt(Math.max(1, s.bb[c] / s.n - mb * mb));
      const gain = clamp(sb / sa, 0.6, 1.6);
      g.push(gain); o.push(mb - gain * ma);
    }
    return { di: nb.di, dj: nb.dj, gain: g, offset: o };
  });
  const full = 2 * HALF_OVERLAP, zero = W / 2;
  const fall = (d) => (d <= full ? 1 : d >= zero ? 0 : 0.5 * (1 + Math.cos((Math.PI * (d - full)) / (zero - full))));
  const out = Buffer.alloc(px.length);
  for (let y = 0; y < W; y++) {
    for (let x = 0; x < W; x++) {
      const k = (y * W + x) * 3;
      let wsum = 0;
      const acc = [0, 0, 0];
      for (const cr of corr) {
        // distance into the frame from the edge(s) shared with this neighbour
        const dx = cr.di < 0 ? x : cr.di > 0 ? W - 1 - x : -1;
        const dy = cr.dj < 0 ? y : cr.dj > 0 ? W - 1 - y : -1;
        const w = fall(Math.max(dx, dy));
        if (!w) continue;
        wsum += w;
        for (let c = 0; c < 3; c++) acc[c] += w * (cr.gain[c] * px[k + c] + cr.offset[c]);
      }
      for (let c = 0; c < 3; c++) {
        const v = wsum === 0 ? px[k + c] : wsum >= 1 ? acc[c] / wsum : acc[c] + (1 - wsum) * px[k + c];
        out[k + c] = clamp(Math.round(v), 0, 255);
      }
    }
  }
  return { px: out, corrections: corr.map((c) => ({ ...c, gain: c.gain.map((v) => +v.toFixed(3)), offset: c.offset.map((v) => +v.toFixed(1)) })) };
}

/**
 * Stitched preview of finished frames [{i, j, buf}] at `scale` (0.25 = 1 m/px).
 * The canvas spans the cores of all given cells; empty cells show a light background.
 * Returns { data (raw RGB), width, height, i0, j0 }.
 */
export async function buildMosaic(frames, scale, background = [232, 228, 220]) {
  const is = frames.map((f) => f.i), js = frames.map((f) => f.j);
  const i0 = Math.min(...is), i1 = Math.max(...is), j0 = Math.min(...js), j1 = Math.max(...js);
  const core = CELL_PX * scale, fw = Math.round(W * scale);
  const width = Math.round((i1 - i0 + 1) * core), height = Math.round((j1 - j0 + 1) * core);
  const acc = new Float32Array(width * height * 3), wacc = new Float32Array(width * height);
  // weight of a frame pixel (full-res frame coords): 1 inside the core, linear ramp over
  // +-FEATHER_PX around each core edge, so two neighbours' weights sum to 1 across the edge.
  const lo = HALF_OVERLAP - FEATHER_PX, hi = W - HALF_OVERLAP + FEATHER_PX, ramp = 2 * FEATHER_PX;
  const w1 = (t) => clamp((t - lo) / ramp, 0, 1) * clamp((hi - t) / ramp, 0, 1);
  const wTab = Float32Array.from({ length: fw }, (_, u) => w1((u + 0.5) / scale));
  for (const f of frames) {
    const { data } = await sharp(f.buf).removeAlpha().resize(fw, fw, { kernel: "lanczos3" }).raw().toBuffer({ resolveWithObject: true });
    const fx = Math.round((f.i - i0) * core - HALF_OVERLAP * scale), fy = Math.round((f.j - j0) * core - HALF_OVERLAP * scale);
    for (let v = 0; v < fw; v++) {
      const Y = fy + v; if (Y < 0 || Y >= height) continue;
      for (let u = 0; u < fw; u++) {
        const X = fx + u; if (X < 0 || X >= width) continue;
        const w = wTab[u] * wTab[v]; if (!w) continue;
        const k = (v * fw + u) * 3, K = Y * width + X;
        wacc[K] += w;
        acc[K * 3] += w * data[k]; acc[K * 3 + 1] += w * data[k + 1]; acc[K * 3 + 2] += w * data[k + 2];
      }
    }
  }
  const out = Buffer.alloc(width * height * 3);
  for (let K = 0; K < width * height; K++) {
    const w = wacc[K];
    for (let c = 0; c < 3; c++) out[K * 3 + c] = w > 1e-3 ? Math.round(acc[K * 3 + c] / w) : background[c];
  }
  return { data: out, width, height, i0, j0 };
}
