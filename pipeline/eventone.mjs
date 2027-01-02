// Low-frequency tone of the green (#126). Every cell is drawn on its own, so whole cells of
// forest come out a little lighter or darker than their neighbours; the stitch hides the edge
// but not the slow step, and zoomed out the forest looks like a patchwork. The mean colour of
// the green pixels of each green cell is moved part-way to the Gaussian-smoothed mean
// of the green cells around it. The shift is one smooth field over the whole canvas (bilinear
// between cell centres), weighted per pixel by how green it is, so it adds no seam and leaves
// water, roads, roofs and sand alone.
import { CELL_PX } from "./grid.mjs";

export const EVEN_TONE = "even-tone-v1";
export const SIGMA = 1.5, STRENGTH = 0.7, MAX_SHIFT = 24;
/** A cell counts from GREEN[0] green share, fully from GREEN[1]: no jump at a threshold. */
export const GREEN = [0.4, 0.7];
/** Shifts are rounded to this many levels, so a re-roll does not rewrite cells far away. */
export const QUANTUM = 1;
const RADIUS = 3; // cells (2 sigma)
const STEP = 4; // pixel sampling of the cell means
const ramp = (v) => (v <= 0 ? 0 : v >= 1 ? 1 : v * v * (3 - 2 * v));

/** 0..1: how much a pixel counts as vegetation (soft, so the shift has no hard pixel mask). */
export function green(r, g, b) {
  return ramp((g - 1.02 * r) / 14) * ramp((g - 1.15 * b) / 14);
}

/** Green share and mean green colour of a raw RGB core. */
export function greenStats(rgb, size = CELL_PX) {
  let n = 0, w = 0;
  const s = [0, 0, 0];
  for (let y = 0; y < size; y += STEP) for (let x = 0; x < size; x += STEP) {
    const p = (y * size + x) * 3, k = green(rgb[p], rgb[p + 1], rgb[p + 2]);
    n++; w += k;
    for (let c = 0; c < 3; c++) s[c] += k * rgb[p + c];
  }
  return { share: w / n, mean: w > 0 ? s.map((v) => v / w) : null };
}

/** Per-cell colour shifts: Map "i,j" -> [r, g, b], from [{ i, j, share, mean }]. */
export function toneShifts(cells, { sigma = SIGMA, strength = STRENGTH, max = MAX_SHIFT } = {}) {
  const ok = cells.map((c) => ({ ...c, w: c.mean ? ramp((c.share - GREEN[0]) / (GREEN[1] - GREEN[0])) : 0 })).filter((c) => c.w > 0);
  const at = new Map(ok.map((c) => [`${c.i},${c.j}`, c]));
  const R = RADIUS, out = new Map();
  for (const c of ok) {
    let w = 0;
    const s = [0, 0, 0];
    for (let dj = -R; dj <= R; dj++) for (let di = -R; di <= R; di++) {
      const n = at.get(`${c.i + di},${c.j + dj}`);
      if (!n) continue;
      const k = n.w * Math.exp(-(di * di + dj * dj) / (2 * sigma * sigma));
      w += k;
      for (let q = 0; q < 3; q++) s[q] += k * n.mean[q];
    }
    // + 0 turns -0 into 0
    const sh = s.map((v, q) => Math.round((c.w * Math.max(-max, Math.min(max, strength * (v / w - c.mean[q])))) / QUANTUM) * QUANTUM + 0);
    if (sh.some((v) => v !== 0)) out.set(`${c.i},${c.j}`, sh);
  }
  return out;
}

/** The core of cell (i, j) with the shift field applied; the same buffer when nothing applies. */
export function applyShifts(rgb, i, j, shifts, size = CELL_PX) {
  const sh = [];
  let any = false;
  for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
    const v = shifts.get(`${i + di},${j + dj}`);
    if (v) any = true;
    sh.push(v ?? [0, 0, 0]);
  }
  if (!any) return rgb;
  const out = Buffer.alloc(rgb.length);
  for (let y = 0; y < size; y++) {
    const v = (y + 0.5) / size - 0.5, y0 = v < 0 ? 0 : 1, fy = v < 0 ? v + 1 : v;
    for (let x = 0; x < size; x++) {
      const p = (y * size + x) * 3;
      const r = rgb[p], g = rgb[p + 1], b = rgb[p + 2];
      const k = green(r, g, b);
      if (k === 0) {
        out[p] = r; out[p + 1] = g; out[p + 2] = b;
        continue;
      }
      const u = (x + 0.5) / size - 0.5, x0 = u < 0 ? 0 : 1, fx = u < 0 ? u + 1 : u;
      const a = sh[y0 * 3 + x0], sb = sh[y0 * 3 + x0 + 1], c = sh[y0 * 3 + 3 + x0], d = sh[y0 * 3 + 4 + x0];
      const mfx = 1 - fx, mfy = 1 - fy;
      const f0 = (a[0] * mfx + sb[0] * fx) * mfy + (c[0] * mfx + d[0] * fx) * fy;
      const f1 = (a[1] * mfx + sb[1] * fx) * mfy + (c[1] * mfx + d[1] * fx) * fy;
      const f2 = (a[2] * mfx + sb[2] * fx) * mfy + (c[2] * mfx + d[2] * fx) * fy;
      const o0 = r + k * f0, o1 = g + k * f1, o2 = b + k * f2;
      out[p] = o0 < 0 ? 0 : o0 > 255 ? 255 : Math.round(o0);
      out[p + 1] = o1 < 0 ? 0 : o1 > 255 ? 255 : Math.round(o1);
      out[p + 2] = o2 < 0 ? 0 : o2 > 255 ? 255 : Math.round(o2);
    }
  }
  return out;
}

/** Shifts of a placed map: [{ i, j, sea }] and a reader of their raw cores. Open-sea cells have none. */
export function evenTone(cells, read) {
  return process.env.EVEN_TONE === "0" ? new Map() : toneShifts(cells.filter((c) => !c.sea).map((c) => ({ i: c.i, j: c.j, ...greenStats(read(c)) })));
}
