// Procedural open sea for cells whose whole core lies offshore (pipeline/sea.json, from
// the OSM coastline). On such frames the image model either returned the style
// reference tile or invented land (#46), so these cells are drawn here instead: no
// Google render and no xAI call.
//
// procedural-sea-v2 (#35), v3: swell follows a smoothed coastline (no seam at the river mouth):
//  - everything is a function of canvas pixel coordinates, so neighbouring sea frames
//    are identical in their overlap;
//  - colour: offshore gradient in the model's sea palette, broken up by low-frequency
//    patches (turquoise vs blue) and dithered so 8-bit steps do not show as bands;
//  - swell: crest lines roughly parallel to the coast, domain-warped with fractal noise
//    and with a spacing that drifts, so nothing repeats; each crest is broken into
//    segments of its own, which thin out offshore, as in the model's surf;
//  - foam: a soft bright crest line, then lacy white water trailing seaward, then a few
//    loose streaks between crests;
//  - optional `tint(X, Y)`: a smooth RGB offset field. The stitcher (stitch.mjs) fits it
//    to the water of the model-drawn coast cells around the sea, so the procedural sea
//    continues their colour without per-cell tone steps.
import { swellOrigin } from "./beach.mjs";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CELL_PX, FRAME_PX } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
export const SEA = JSON.parse(fs.readFileSync(path.join(here, "sea.json"), "utf8"));
export const SEA_IDS = new Set(SEA.cells.map((c) => c.id));
export const SEA_MODEL = "procedural-sea-v3";

const W = FRAME_PX;
// Palette sampled from model-drawn sea (art-direction.md): distance offshore in canvas px -> RGB.
const STOPS = [[0, [62, 178, 172]], [300, [40, 166, 182]], [800, [22, 146, 172]], [1500, [10, 124, 156]], [2600, [6, 108, 146]]];
const BLUE = [18, 118, 168], GREEN = [44, 168, 160];
const FOAM = [244, 249, 246];

// The swell follows a smoothed coastline (Gaussian, sigma 4 samples = 256 px): the real
// coastline jumps by about 300 px at the river mouth (x -1408 to -1344), and following it
// exactly bent the swell lines into a vertical seam there (v3 fix).
const SMOOTH_PY = (() => {
  const py = SEA.coast.py, out = new Float64Array(py.length), S = 4;
  for (let k = 0; k < py.length; k++) {
    let s = 0, w = 0;
    for (let d = -3 * S; d <= 3 * S; d++) {
      const q = Math.max(0, Math.min(py.length - 1, k + d)), g = Math.exp(-(d * d) / (2 * S * S));
      s += g * py[q]; w += g;
    }
    out[k] = s / w;
  }
  return out;
})();
function coastPy(px) {
  const { x0_px, step_px } = SEA.coast, py = SMOOTH_PY;
  const t = (px - x0_px) / step_px;
  const k = Math.max(0, Math.min(py.length - 2, Math.floor(t)));
  const f = Math.max(0, Math.min(1, t - k));
  const u = f * f * (3 - 2 * f); // smooth between samples too
  return py[k] * (1 - u) + py[k + 1] * u;
}

// ---- deterministic gradient noise on canvas coordinates ----
function hash(x, y, s = 0) {
  let h = (x * 374761393 + y * 668265263 + s * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}
function grad(ix, iy, s, dx, dy) {
  const a = hash(ix, iy, s) * Math.PI * 2;
  return Math.cos(a) * dx + Math.sin(a) * dy;
}
const fade = (t) => t * t * t * (t * (t * 6 - 15) + 10);
/** 2D Perlin noise, roughly in [-0.7, 0.7]. */
function perlin(x, y, s = 0) {
  const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
  const u = fade(fx), v = fade(fy);
  const a = grad(ix, iy, s, fx, fy), b = grad(ix + 1, iy, s, fx - 1, fy);
  const c = grad(ix, iy + 1, s, fx, fy - 1), d = grad(ix + 1, iy + 1, s, fx - 1, fy - 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
/** Fractal sum, about [-1, 1]. */
function fbm(x, y, oct, s = 0) {
  let sum = 0, amp = 1, norm = 0;
  for (let o = 0; o < oct; o++) { sum += amp * perlin(x, y, s + o * 31); norm += amp; amp *= 0.5; x *= 2.03; y *= 2.03; }
  return (sum / norm) * 1.6;
}
const smooth = (e0, e1, x) => { const t = Math.max(0, Math.min(1, (x - e0) / (e1 - e0))); return t * t * (3 - 2 * t); };

function palette(d) {
  if (d <= 0) return STOPS[0][1].slice();
  for (let k = 1; k < STOPS.length; k++) {
    if (d <= STOPS[k][0]) {
      const [d0, c0] = STOPS[k - 1], [d1, c1] = STOPS[k];
      const t = smooth(0, 1, (d - d0) / (d1 - d0));
      return c0.map((v, i) => v + (c1[i] - v) * t);
    }
  }
  return STOPS.at(-1)[1].slice();
}

/** Sea colour of one canvas pixel (X, Y): [r, g, b] as floats, before tint and dither. */
export function seaPixel(X, Y, coastY = coastPy(X)) {
  const d = Math.max(0, Y - coastY); // px offshore, down the screen
  const off = Math.min(1, d / 2600);
  // base colour with low-frequency patches
  const col = palette(d + 160 * fbm(X / 900, Y / 900, 3, 1));
  const patch = fbm(X / 620, Y / 520, 3, 2);
  const mix = patch > 0 ? GREEN : BLUE, pw = Math.min(1, Math.abs(patch)) * 0.28;
  for (let c = 0; c < 3; c++) col[c] += (mix[c] - col[c]) * pw;

  // swell: warped distance offshore, drifting spacing
  const dw = d + 90 * fbm(X / 520, Y / 440, 3, 3) + 22 * fbm(X / 120, Y / 90, 2, 4);
  const spacing = 165 + 0.045 * Math.min(d, 2600) + 45 * fbm(X / 1400, Y / 1400, 2, 5);
  const phase = dw / spacing;
  const n = Math.floor(phase), f = phase - n;
  // each crest has its own breaks along its length; fewer and shorter offshore
  const along = X / 420 + 0.35 * fbm(X / 260, n * 0.37, 2, 6);
  const seg = fbm(along, n * 1.913, 3, 7);
  const show = smooth(-0.45 + 0.4 * off, -0.1 + 0.4 * off, seg) * (1 - 0.45 * off);

  // crest line (soft, about 4-8 px), then lace seaward of it
  const crestW = (5 + 4 * (0.5 + 0.5 * fbm(X / 80, n * 3.1, 2, 8))) / spacing;
  const line = f < crestW ? smooth(crestW, crestW * 0.35, f) : 0;
  const trail = (0.16 + 0.1 * (0.5 + 0.5 * fbm(X / 200, n * 2.3, 2, 9))) * (1 - 0.5 * off);
  let lace = 0;
  if (f >= crestW * 0.6 && f < crestW + trail) {
    const t = (f - crestW) / trail; // 0 at the crest, 1 at the end of the white water
    const tex = 0.6 * fbm(X / 14, Y / 6, 3, 10) + 0.4 * fbm(X / 40, Y / 14, 2, 11);
    lace = smooth(-0.15 + 0.9 * t, 0.05 + 0.9 * t, tex) * (1 - t * 0.6);
  }
  let foam = Math.max(line * 0.95, lace * 0.85) * show;
  // loose streaks between crests
  const streak = fbm(X / 36, Y / 5, 2, 12);
  const streakMask = smooth(-0.1, 0.5, fbm(X / 420, Y / 300, 2, 13));
  foam = Math.max(foam, smooth(0.5, 0.75, streak) * 0.55 * streakMask * (1 - 0.6 * off));

  // light swell shading: darker face just shoreward of the crest, lighter behind it
  const shade = f > 0.82 ? -0.07 * smooth(0.82, 1, f) : f < 0.35 ? 0.05 * (1 - f / 0.35) : 0;
  const k = shade * show + 0.03 * fbm(X / 60, Y / 30, 2, 14);
  for (let c = 0; c < 3; c++) {
    let v = col[c] + (k > 0 ? (255 - col[c]) * k : col[c] * k);
    col[c] = v + (FOAM[c] - v) * Math.min(1, foam);
  }
  col.foam = foam;
  return col;
}

/**
 * Raw RGB (w x h x 3) of the canvas region at (X0, Y0).
 * tint(X, Y) -> [dr, dg, db] (optional) shifts the water colour; foam stays white.
 */
export function drawSeaRegion(X0, Y0, w, h, { tint = null } = {}) {
  const out = Buffer.alloc(w * h * 3);
  const coast = new Float64Array(w);
  for (let x = 0; x < w; x++) coast[x] = coastPy(X0 + x);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const X = X0 + x, Y = Y0 + y;
      const col = seaPixel(X, Y, swellOrigin(X, Y, coast[x]));
      const t = tint ? tint(X, Y) : null;
      const keep = 1 - Math.min(1, col.foam);
      const dither = hash(X, Y, 99) - 0.5;
      const k = (y * w + x) * 3;
      for (let c = 0; c < 3; c++) {
        const v = col[c] + (t ? t[c] * keep : 0) + dither;
        out[k + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
      }
    }
  }
  return out;
}

/** Raw RGB (1024 x 1024 x 3) of the frame of sea cell (i, j). */
export function drawSea(i, j, opts = {}) {
  return drawSeaRegion(i * CELL_PX - W / 2, j * CELL_PX - W / 2, W, W, opts);
}

// ---- procedural river water (#138) ----
// Fresh water is a darker, greener teal than the sea (owner decision 2026-11-28; the same
// shift as river.mjs's recolour: hue 14 degrees toward green, value x 0.78, saturation
// x 0.9), calm: no swell and no foam, only soft patches and fine ripples along the flow.
export const RIVER_WATER_MODEL = "procedural-river-v1";
const RIVER_BASE = [40, 166, 182], RIVER_HUE = -14, RIVER_VALUE = 0.78, RIVER_SAT = 0.9;
function toRiverTeal([r, g, b]) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  let h = 0;
  if (d) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  h = (h * 60 + 360 + RIVER_HUE) % 360;
  const s = (mx ? d / mx : 0) * RIVER_SAT, v = mx * RIVER_VALUE;
  const c = v * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = v - c;
  const [R, G, B] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  return [R + m, G + m, B + m];
}
/** River colour of one canvas pixel (X, Y): [r, g, b] floats, before tint and dither. */
export function riverPixel(X, Y) {
  const col = RIVER_BASE.slice();
  const patch = fbm(X / 380, Y / 380, 3, 21);
  const mix = patch > 0 ? GREEN : BLUE, pw = Math.min(1, Math.abs(patch)) * 0.22;
  for (let c = 0; c < 3; c++) col[c] += (mix[c] - col[c]) * pw;
  const out = toRiverTeal(col);
  // ripples: short, soft streaks; slightly lighter and darker
  const rip = 0.05 * fbm(X / 22, Y / 7, 2, 22) + 0.03 * fbm(X / 90, Y / 40, 2, 23);
  for (let c = 0; c < 3; c++) out[c] += rip > 0 ? (255 - out[c]) * rip : out[c] * rip;
  return out;
}

/** Per-pixel water colour with tint and dither, as drawSeaRegion makes it. */
export function waterColour(X, Y, { river = 0, coastY = coastPy(X), seaTint = null, riverTint = null } = {}) {
  let sea = null, riv = null;
  if (river < 1) {
    sea = seaPixel(X, Y, coastY);
    const t = seaTint ? seaTint(X, Y) : null, keep = 1 - Math.min(1, sea.foam);
    if (t) for (let c = 0; c < 3; c++) sea[c] += t[c] * keep;
  }
  if (river > 0) {
    riv = riverPixel(X, Y);
    const t = riverTint ? riverTint(X, Y) : null;
    if (t) for (let c = 0; c < 3; c++) riv[c] += t[c];
  }
  const dither = hash(X, Y, 99) - 0.5;
  return [0, 1, 2].map((c) => (sea ? sea[c] * (1 - river) : 0) + (riv ? riv[c] * river : 0) + dither);
}
export { coastPy };

/**
 * Untinted sea of a region as floats: rgb + dither (3 per px) and the tint weight
 * (1 - foam), so a caller can add a tint field later and get exactly drawSeaRegion's
 * values: round(rgb + tint * keep). Used by the worker pool in seapool.mjs.
 */
export function seaRegionFloat(X0, Y0, w, h) {
  const rgb = new Float32Array(w * h * 3), keep = new Float32Array(w * h);
  for (let x = 0; x < w; x++) {
    const cy = coastPy(X0 + x);
    for (let y = 0; y < h; y++) {
      const X = X0 + x, Y = Y0 + y, col = seaPixel(X, Y, swellOrigin(X, Y, cy)), q = y * w + x, dither = hash(X, Y, 99) - 0.5;
      keep[q] = 1 - Math.min(1, col.foam);
      for (let c = 0; c < 3; c++) rgb[q * 3 + c] = col[c] + dither;
    }
  }
  return { rgb, keep };
}
