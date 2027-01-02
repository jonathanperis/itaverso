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
import { beachLine, swellOrigin, swellOriginFromLine } from "./beach.mjs";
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
  let lastValid = 0;
  for (let k = 0; k < py.length; k++) {
    if (py[k] !== null && py[k] !== undefined && Number.isFinite(py[k])) { lastValid = py[k]; break; }
  }
  for (let k = 0; k < py.length; k++) {
    let s = 0, w = 0;
    for (let d = -3 * S; d <= 3 * S; d++) {
      const q = Math.max(0, Math.min(py.length - 1, k + d));
      const v = py[q];
      if (v === null || v === undefined || !Number.isFinite(v)) continue;
      const g = Math.exp(-(d * d) / (2 * S * S));
      s += g * v; w += g;
    }
    if (w > 0) { out[k] = s / w; lastValid = out[k]; }
    else out[k] = lastValid;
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
const GRAD_LUT_SIZE = 4096;
const GRAD_COS = new Float64Array(GRAD_LUT_SIZE);
const GRAD_SIN = new Float64Array(GRAD_LUT_SIZE);
for (let i = 0; i < GRAD_LUT_SIZE; i++) {
  const a = (i / GRAD_LUT_SIZE) * Math.PI * 2;
  GRAD_COS[i] = Math.cos(a);
  GRAD_SIN[i] = Math.sin(a);
}
function hashInt(x, y, s = 0) {
  let h = (x * 374761393 + y * 668265263 + s * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return (h ^ (h >>> 16)) >>> 0;
}
function hash(x, y, s = 0) {
  return hashInt(x, y, s) / 4294967296;
}
function grad(ix, iy, s, dx, dy) {
  const idx = hashInt(ix, iy, s) >>> 20;
  return GRAD_COS[idx] * dx + GRAD_SIN[idx] * dy;
}
/** 2D Perlin noise, roughly in [-0.7, 0.7]. */
function perlin(x, y, s = 0) {
  const ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
  const u = fx * fx * fx * (fx * (fx * 6 - 15) + 10);
  const v = fy * fy * fy * (fy * (fy * 6 - 15) + 10);
  const a = grad(ix, iy, s, fx, fy), b = grad(ix + 1, iy, s, fx - 1, fy);
  const c = grad(ix, iy + 1, s, fx, fy - 1), d = grad(ix + 1, iy + 1, s, fx - 1, fy - 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
/** Fractal sum, about [-1, 1] (specialized 2/3-octave helpers keep IEEE-754 order exact). */
function fbm2(x, y, s = 0) {
  const p0 = perlin(x, y, s);
  const p1 = perlin(x * 2.03, y * 2.03, s + 31);
  return ((p0 + 0.5 * p1) / 1.5) * 1.6;
}
function fbm3(x, y, s = 0) {
  const p0 = perlin(x, y, s);
  const x1 = x * 2.03, y1 = y * 2.03;
  const p1 = perlin(x1, y1, s + 31);
  const p2 = perlin(x1 * 2.03, y1 * 2.03, s + 62);
  return ((p0 + 0.5 * p1 + 0.25 * p2) / 1.75) * 1.6;
}
const smooth = (e0, e1, x) => { const t = Math.max(0, Math.min(1, (x - e0) / (e1 - e0))); return t * t * (3 - 2 * t); };

const STOP0 = STOPS[0][1], STOP_LAST = STOPS[STOPS.length - 1][1];
function paletteInto(d, out) {
  if (d <= 0) { out[0] = STOP0[0]; out[1] = STOP0[1]; out[2] = STOP0[2]; return; }
  for (let k = 1; k < STOPS.length; k++) {
    const s1 = STOPS[k];
    if (d <= s1[0]) {
      const s0 = STOPS[k - 1], d0 = s0[0], c0 = s0[1], c1 = s1[1];
      const t = smooth(0, 1, (d - d0) / (s1[0] - d0));
      out[0] = c0[0] + (c1[0] - c0[0]) * t;
      out[1] = c0[1] + (c1[1] - c0[1]) * t;
      out[2] = c0[2] + (c1[2] - c0[2]) * t;
      return;
    }
  }
  out[0] = STOP_LAST[0]; out[1] = STOP_LAST[1]; out[2] = STOP_LAST[2];
}

/** Zero-alloc sea pixel colour into `out` [r, g, b], returning foam. Optional `crestCache` caches pure (X, n) terms. */
export function seaPixelInto(X, Y, coastY, out, crestCache = null) {
  const d = Math.max(0, Y - coastY); // px offshore, down the screen
  const off = Math.min(1, d / 2600);
  // base colour with low-frequency patches
  paletteInto(d + 160 * fbm3(X / 900, Y / 900, 1), out);
  const patch = fbm3(X / 620, Y / 520, 2);
  const mix = patch > 0 ? GREEN : BLUE, pw = Math.min(1, Math.abs(patch)) * 0.28;
  let r = out[0] + (mix[0] - out[0]) * pw;
  let g = out[1] + (mix[1] - out[1]) * pw;
  let b = out[2] + (mix[2] - out[2]) * pw;

  // swell: warped distance offshore, drifting spacing
  const dw = d + 90 * fbm3(X / 520, Y / 440, 3) + 22 * fbm2(X / 120, Y / 90, 4);
  const spacing = 165 + 0.045 * Math.min(d, 2600) + 45 * fbm2(X / 1400, Y / 1400, 5);
  const phase = dw / spacing;
  const n = Math.floor(phase), f = phase - n;
  // each crest has its own breaks along its length; fewer and shorter offshore
  let seg, crestPx, trailBase;
  if (crestCache && crestCache.n === n) {
    seg = crestCache.seg;
    crestPx = crestCache.crestPx;
    trailBase = crestCache.trailBase;
  } else {
    const along = X / 420 + 0.35 * fbm2(X / 260, n * 0.37, 6);
    seg = fbm3(along, n * 1.913, 7);
    crestPx = 5 + 4 * (0.5 + 0.5 * fbm2(X / 80, n * 3.1, 8));
    trailBase = 0.16 + 0.1 * (0.5 + 0.5 * fbm2(X / 200, n * 2.3, 9));
    if (crestCache) {
      crestCache.n = n;
      crestCache.seg = seg;
      crestCache.crestPx = crestPx;
      crestCache.trailBase = trailBase;
    }
  }
  const show = smooth(-0.45 + 0.4 * off, -0.1 + 0.4 * off, seg) * (1 - 0.45 * off);

  // crest line (soft, about 4-8 px), then lace seaward of it (skip when show === 0)
  let foam = 0;
  if (show > 0) {
    const crestW = crestPx / spacing;
    const line = f < crestW ? smooth(crestW, crestW * 0.35, f) : 0;
    const trail = trailBase * (1 - 0.5 * off);
    let lace = 0;
    if (f >= crestW * 0.6 && f < crestW + trail) {
      const t = (f - crestW) / trail; // 0 at the crest, 1 at the end of the white water
      const tex = 0.6 * fbm3(X / 14, Y / 6, 10) + 0.4 * fbm2(X / 40, Y / 14, 11);
      lace = smooth(-0.15 + 0.9 * t, 0.05 + 0.9 * t, tex) * (1 - t * 0.6);
    }
    foam = Math.max(line * 0.95, lace * 0.85) * show;
  }
  // loose streaks between crests (skip streakMask when smooth(0.5, 0.75, streak) === 0)
  const streak = fbm2(X / 36, Y / 5, 12);
  if (streak > 0.5) {
    const streakMask = smooth(-0.1, 0.5, fbm2(X / 420, Y / 300, 13));
    const sf = smooth(0.5, 0.75, streak) * 0.55 * streakMask * (1 - 0.6 * off);
    if (sf > foam) foam = sf;
  }

  // light swell shading: darker face just shoreward of the crest, lighter behind it
  const shade = show > 0
    ? (f > 0.82 ? -0.07 * smooth(0.82, 1, f) : f < 0.35 ? 0.05 * (1 - f / 0.35) : 0)
    : 0;
  const k = shade * show + 0.03 * fbm2(X / 60, Y / 30, 14);
  r += k > 0 ? (255 - r) * k : r * k;
  g += k > 0 ? (255 - g) * k : g * k;
  b += k > 0 ? (255 - b) * k : b * k;
  const foamClamped = Math.min(1, foam);
  out[0] = r + (FOAM[0] - r) * foamClamped;
  out[1] = g + (FOAM[1] - g) * foamClamped;
  out[2] = b + (FOAM[2] - b) * foamClamped;
  return foam;
}

/** Sea colour of one canvas pixel (X, Y): [r, g, b] as floats, before tint and dither. */
export function seaPixel(X, Y, coastY = coastPy(X)) {
  const col = [0, 0, 0];
  col.foam = seaPixelInto(X, Y, coastY, col);
  return col;
}

/**
 * Raw RGB (w x h x 3) of the canvas region at (X0, Y0).
 * tint(X, Y) -> [dr, dg, db] (optional) shifts the water colour; foam stays white.
 */
export function drawSeaRegion(X0, Y0, w, h, { tint = null } = {}) {
  const out = Buffer.alloc(w * h * 3);
  const coast = new Float64Array(w);
  const bls = new Array(w);
  for (let x = 0; x < w; x++) {
    const X = X0 + x;
    coast[x] = coastPy(X);
    bls[x] = beachLine(X);
  }
  const colN = new Float64Array(w).fill(NaN);
  const colSeg = new Float64Array(w);
  const colCrest = new Float64Array(w);
  const colTrail = new Float64Array(w);
  const col = new Float64Array(3);
  const tintBuf = new Float64Array(3);
  const tintInto = tint?.into || null;
  const crestCache = { n: NaN, seg: 0, crestPx: 0, trailBase: 0 };
  for (let y = 0; y < h; y++) {
    const Y = Y0 + y;
    for (let x = 0; x < w; x++) {
      const X = X0 + x;
      crestCache.n = colN[x];
      if (!Number.isNaN(crestCache.n)) {
        crestCache.seg = colSeg[x];
        crestCache.crestPx = colCrest[x];
        crestCache.trailBase = colTrail[x];
      }
      const foam = seaPixelInto(X, Y, swellOriginFromLine(Y, coast[x], bls[x]), col, crestCache);
      if (crestCache.n !== colN[x]) {
        colN[x] = crestCache.n;
        colSeg[x] = crestCache.seg;
        colCrest[x] = crestCache.crestPx;
        colTrail[x] = crestCache.trailBase;
      }
      let t0 = 0, t1 = 0, t2 = 0;
      if (tint) {
        const keep = 1 - Math.min(1, foam);
        if (tintInto) {
          tintInto(X, Y, tintBuf);
          t0 = tintBuf[0] * keep; t1 = tintBuf[1] * keep; t2 = tintBuf[2] * keep;
        } else {
          const t = tint(X, Y);
          if (t) { t0 = t[0] * keep; t1 = t[1] * keep; t2 = t[2] * keep; }
        }
      }
      const dither = hash(X, Y, 99) - 0.5;
      const k = (y * w + x) * 3;
      const v0 = col[0] + t0 + dither;
      const v1 = col[1] + t1 + dither;
      const v2 = col[2] + t2 + dither;
      out[k] = v0 < 0 ? 0 : v0 > 255 ? 255 : Math.round(v0);
      out[k + 1] = v1 < 0 ? 0 : v1 > 255 ? 255 : Math.round(v1);
      out[k + 2] = v2 < 0 ? 0 : v2 > 255 ? 255 : Math.round(v2);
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
function toRiverTealInto(r, g, b, out) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  let h = 0;
  if (d) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  h = (h * 60 + 360 + RIVER_HUE) % 360;
  const s = (mx ? d / mx : 0) * RIVER_SAT, v = mx * RIVER_VALUE;
  const c = v * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = v - c;
  let R, G, B;
  if (h < 60) { R = c; G = x; B = 0; }
  else if (h < 120) { R = x; G = c; B = 0; }
  else if (h < 180) { R = 0; G = c; B = x; }
  else if (h < 240) { R = 0; G = x; B = c; }
  else if (h < 300) { R = x; G = 0; B = c; }
  else { R = c; G = 0; B = x; }
  out[0] = R + m; out[1] = G + m; out[2] = B + m;
}
/** Zero-alloc river pixel colour into `out` [r, g, b]. */
export function riverPixelInto(X, Y, out) {
  const patch = fbm3(X / 380, Y / 380, 21);
  const mix = patch > 0 ? GREEN : BLUE, pw = Math.min(1, Math.abs(patch)) * 0.22;
  const r = RIVER_BASE[0] + (mix[0] - RIVER_BASE[0]) * pw;
  const g = RIVER_BASE[1] + (mix[1] - RIVER_BASE[1]) * pw;
  const b = RIVER_BASE[2] + (mix[2] - RIVER_BASE[2]) * pw;
  toRiverTealInto(r, g, b, out);
  // ripples: short, soft streaks; slightly lighter and darker
  const rip = 0.05 * fbm2(X / 22, Y / 7, 22) + 0.03 * fbm2(X / 90, Y / 40, 23);
  out[0] += rip > 0 ? (255 - out[0]) * rip : out[0] * rip;
  out[1] += rip > 0 ? (255 - out[1]) * rip : out[1] * rip;
  out[2] += rip > 0 ? (255 - out[2]) * rip : out[2] * rip;
}
/** River colour of one canvas pixel (X, Y): [r, g, b] floats, before tint and dither. */
export function riverPixel(X, Y) {
  const out = [0, 0, 0];
  riverPixelInto(X, Y, out);
  return out;
}

/** Zero-alloc waterColour into `out` [r, g, b]. */
export function waterColourInto(X, Y, river, coastY, seaTint, riverTint, out, tmpSea, tmpRiv, tmpTint, crestCache = null) {
  let s0 = 0, s1 = 0, s2 = 0;
  if (river < 1) {
    const foam = seaPixelInto(X, Y, coastY, tmpSea, crestCache);
    s0 = tmpSea[0]; s1 = tmpSea[1]; s2 = tmpSea[2];
    if (seaTint) {
      const keep = 1 - Math.min(1, foam);
      if (seaTint.into) { seaTint.into(X, Y, tmpTint); s0 += tmpTint[0] * keep; s1 += tmpTint[1] * keep; s2 += tmpTint[2] * keep; }
      else { const t = seaTint(X, Y); if (t) { s0 += t[0] * keep; s1 += t[1] * keep; s2 += t[2] * keep; } }
    }
  }
  let r0 = 0, r1 = 0, r2 = 0;
  if (river > 0) {
    riverPixelInto(X, Y, tmpRiv);
    r0 = tmpRiv[0]; r1 = tmpRiv[1]; r2 = tmpRiv[2];
    if (riverTint) {
      if (riverTint.into) { riverTint.into(X, Y, tmpTint); r0 += tmpTint[0]; r1 += tmpTint[1]; r2 += tmpTint[2]; }
      else { const t = riverTint(X, Y); if (t) { r0 += t[0]; r1 += t[1]; r2 += t[2]; } }
    }
  }
  const dither = hash(X, Y, 99) - 0.5;
  const mr = 1 - river;
  out[0] = (river < 1 ? s0 * mr : 0) + (river > 0 ? r0 * river : 0) + dither;
  out[1] = (river < 1 ? s1 * mr : 0) + (river > 0 ? r1 * river : 0) + dither;
  out[2] = (river < 1 ? s2 * mr : 0) + (river > 0 ? r2 * river : 0) + dither;
}

/** Per-pixel water colour with tint and dither, as drawSeaRegion makes it. */
export function waterColour(X, Y, { river = 0, coastY = coastPy(X), seaTint = null, riverTint = null } = {}) {
  const out = [0, 0, 0], tmpSea = [0, 0, 0], tmpRiv = [0, 0, 0], tmpTint = [0, 0, 0];
  waterColourInto(X, Y, river, coastY, seaTint, riverTint, out, tmpSea, tmpRiv, tmpTint);
  return out;
}
export { coastPy };

/**
 * Untinted sea of a region as floats: rgb + dither (3 per px) and the tint weight
 * (1 - foam), so a caller can add a tint field later and get exactly drawSeaRegion's
 * values: round(rgb + tint * keep). Used by the worker pool in seapool.mjs.
 */
export function seaRegionFloat(X0, Y0, w, h) {
  const rgb = new Float32Array(w * h * 3), keep = new Float32Array(w * h);
  const coast = new Float64Array(w);
  const bls = new Array(w);
  for (let x = 0; x < w; x++) {
    const X = X0 + x;
    coast[x] = coastPy(X);
    bls[x] = beachLine(X);
  }
  const colN = new Float64Array(w).fill(NaN);
  const colSeg = new Float64Array(w);
  const colCrest = new Float64Array(w);
  const colTrail = new Float64Array(w);
  const col = new Float64Array(3);
  const crestCache = { n: NaN, seg: 0, crestPx: 0, trailBase: 0 };
  for (let y = 0; y < h; y++) {
    const Y = Y0 + y;
    const rowOff = y * w;
    for (let x = 0; x < w; x++) {
      const X = X0 + x;
      crestCache.n = colN[x];
      if (!Number.isNaN(crestCache.n)) {
        crestCache.seg = colSeg[x];
        crestCache.crestPx = colCrest[x];
        crestCache.trailBase = colTrail[x];
      }
      const foam = seaPixelInto(X, Y, swellOriginFromLine(Y, coast[x], bls[x]), col, crestCache);
      if (crestCache.n !== colN[x]) {
        colN[x] = crestCache.n;
        colSeg[x] = crestCache.seg;
        colCrest[x] = crestCache.crestPx;
        colTrail[x] = crestCache.trailBase;
      }
      const q = rowOff + x, dither = hash(X, Y, 99) - 0.5;
      keep[q] = 1 - Math.min(1, foam);
      const q3 = q * 3;
      rgb[q3] = col[0] + dither;
      rgb[q3 + 1] = col[1] + dither;
      rgb[q3 + 2] = col[2] + dither;
    }
  }
  return { rgb, keep };
}
