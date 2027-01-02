// One waterline for the beaches (#217). Every coast cell draws its own, up to about 50 m landward
// or 40 m seaward of the OSM coastline, so the beach width jumped from cell to cell and second
// coasts (houses, trees) stayed in the sea. On the stretches below the waterline is this one line:
// the sea's coast line (sea.mjs coastPy, from OSM) plus an offset, set by hand from the widths most
// neighbouring cells draw (by-eye walk of the coast, #217) and interpolated smoothly. water.mjs
// draws procedural sea seaward of it, and sand over drawn sea landward of it (`fill` metres deep).
// Stretches that were already consistent (about x1 to x39), headlands and river mouths are left out.
// Map data (c) OpenStreetMap contributors, ODbL 1.0.
import { CELL_PX } from "./grid.mjs";
import { coastPy } from "./sea.mjs";

export const BEACH_MODEL = "beach-line-v4";
const FADE = 400; // px over which a stretch fades in at its ends
// [cell column, metres seaward of the coast line, metres of drawn sea to fill landward of it]
const STRETCHES = [
  [[-66, -37, 14], [-63, -37, 14], [-62, -33, 16], [-61, -25, 16], [-60, -22, 20], [-58.6, -20, 20], [-58, -14, 10], [-57.2, -6, 4]],
  [[-56.3, 12, 8], [-54, 16, 8], [-52, 20, 8], [-50, 22, 8], [-49, 18, 80], [-48, 8, 85], [-47, -4, 75], [-46, -12, 40], [-45, -16, 30], [-44, -18, 12], [-42, -14, 14],
    [-41, -4, 10], [-40, 8, 8], [-38, 5, 10], [-36, 7, 12], [-34, 4, 12], [-32, 8, 12], [-31, 2, 14], [-30, -4, 60], [-29, -6, 60], [-28, -9, 45], [-27, -10, 20], [-25, -9, 16],
    [-24, 2, 10], [-20, 4, 8], [-18, 6, 8], [-16, 3, 8], [-15, 4, 8], [-14.6, 2, 8]],
  [[-8.3, 24, 8], [-7.5, 30, 55], [-6.5, 36, 55], [-5.5, 36, 30], [-4.65, 35, 20]],
  [[38.4, -14, 10], [39.4, -20, 8], [40.2, -14, 8], [43, -8, 8]],
].map((k) => k.map(([c, o, f]) => [c * CELL_PX, o * 4, f * 4]));

// Stretches where the cells drew pockets of sea or houses on the beach itself: between the line and
// `metres` landward of it everything that is not sand becomes sand, except the stream mouths (real,
// owner 2026-12-02), which stay as narrow channels. [from column, to column, metres, full]; `full`
// repaints the sand too (ghost houses drawn in sand colours).
const ZONES = [[-49.75, -48.95, 106, 1], [-49.75, -48.25, 92, 1], [-48.45, -46.0, 62], [-45.7, -44.4, 16], [-37.8, -35.9, 38], [-30.9, -29.2, 46], [-29.4, -28.1, 40], [-28.6, -27.2, 26], [-31.9, -31.2, 62]].map(([a, b, m, full]) => [a * CELL_PX, b * CELL_PX, m * 4, full ?? 0]);
const STREAMS = [-48.32, -47.76, -46.77, -27.87].map((c) => c * CELL_PX);
const s01 = (v) => (v <= 0 ? 0 : v >= 1 ? 1 : v * v * (3 - 2 * v));
const CACHE_MAX = 65536;
const cache = new Map();
/** { y, fill, w } at canvas X: the line's canvas Y, the fill depth in px, the strength 0..1; null off the stretches. */
export function beachLine(X) {
  if (cache.has(X)) return cache.get(X);
  let r = null;
  for (const k of STRETCHES) {
    if (X <= k[0][0] || X >= k[k.length - 1][0]) continue;
    let q = 0;
    while (X > k[q + 1][0]) q++;
    const t = s01((X - k[q][0]) / (k[q + 1][0] - k[q][0]));
    const off = k[q][1] + (k[q + 1][1] - k[q][1]) * t, fill = k[q][2] + (k[q + 1][2] - k[q][2]) * t;
    const wiggle = 6 * Math.sin(X / 91) + 4 * Math.sin(X / 37.3) + 2 * Math.sin(X / 13.7);
    r = { y: coastPy(X) + off + wiggle, fill, w: s01(Math.min(X - k[0][0], k[k.length - 1][0] - X) / FADE) };
  }
  if (cache.size >= CACHE_MAX) cache.delete(cache.keys().next().value);
  cache.set(X, r);
  return r;
}

let cachedStreamY = NaN;
const cachedStreamMid = new Float64Array(STREAMS.length);
const cachedStreamHalfBase = new Float64Array(STREAMS.length);

/** The sand zone at (X, Y), `d` px seaward of the line (negative: landward): writes [w, stream, full] into `out` and returns true, or returns false off the zones. */
export function sandZoneInto(X, Y, d, out) {
  let w = 0, full = 0, any = false;
  // each zone gives its own strength at this depth; the strongest counts, so overlaps have no step
  for (let i = 0; i < ZONES.length; i++) {
    const z = ZONES[i], a = z[0], b = z[1];
    if (X <= a || X >= b) continue;
    any = true;
    const e = s01(Math.min(X - a, b - X) / 120) * s01((z[2] + d) / 48);
    if (e > w) w = e;
    const fe = z[3] * e;
    if (fe > full) full = fe;
  }
  if (!any) return false;
  if (Y !== cachedStreamY) {
    cachedStreamY = Y;
    const sCommon = 9 * Math.sin(Y / 23.7) + 3 * Math.sin(Y / 9.1);
    for (let i = 0; i < STREAMS.length; i++) {
      const s = STREAMS[i];
      cachedStreamMid[i] = s + 20 * Math.sin(Y / 61 + s) + sCommon;
      cachedStreamHalfBase[i] = 5 + 3 * Math.sin(Y / 37 + s);
    }
  }
  let stream = 0;
  const dAdd = 8 * s01((d + 60) / 60);
  // narrow, meandering and of uneven width, with soft banks; wider at the sea (d near 0)
  for (let i = 0; i < STREAMS.length; i++) {
    const st = 1 - s01((Math.abs(X - cachedStreamMid[i]) - (cachedStreamHalfBase[i] + dAdd)) / 16);
    if (st > stream) stream = st;
  }
  out[0] = w; out[1] = stream; out[2] = full;
  return true;
}
/** The sand zone at (X, Y), `d` px seaward of the line (negative: landward): strength 0..1 and repaint of sand; stream 0..1. Null off the zones. */
export function sandZone(X, Y, d) {
  const tmp = [0, 0, 0];
  return sandZoneInto(X, Y, d, tmp) ? { w: tmp[0], stream: tmp[1], full: tmp[2] } : null;
}
const hash = (x, y) => { let h = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
/** Zero-alloc beach sand colour into `out` [r, g, b]. */
export function sandColourInto(X, Y, d, out) {
  const wet = 1 - 0.08 * (1 - s01(d / 90)), n = (hash(X >> 1, Y >> 1) - 0.5) * 6 + (hash(X >> 4, Y >> 3) - 0.5) * 4;
  out[0] = 250 * wet + n; out[1] = 205 * wet + n; out[2] = 122 * wet + n;
}
/** Beach sand, wetter and darker towards the line (`d` px landward of it). */
export function sandColour(X, Y, d) {
  const out = [0, 0, 0];
  sandColourInto(X, Y, d, out);
  return out;
}

/** Pre-fetched beachLine variant of swellOrigin (avoids per-pixel Map lookup). */
export function swellOriginFromLine(Y, coastY, l) {
  return l ? coastY + (l.y - coastY) * l.w * (1 - s01((Y - l.y) / 600)) : coastY;
}

/**
 * Canvas Y the swell is measured from at (X, Y): the beach line at the shore, easing back to the
 * coast line 600 px out. Used by every procedural sea pixel (composite and open sea alike), so the
 * two wave fields agree where they blend.
 */
export function swellOrigin(X, Y, coastY = coastPy(X)) {
  return swellOriginFromLine(Y, coastY, beachLine(X));
}
