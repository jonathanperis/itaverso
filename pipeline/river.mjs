// River and estuary water colour (owner decision 2026-11-28): fresh water is a darker,
// greener teal than the sea's turquoise.
//  - RIVER_IDS: cells whose frame overlaps the OSM river water: polygons of the river and
//    estuary plus river/stream/canal centrelines (river.json, build_river.py).
//    generate.mjs draws them with the river prompt (RIVER_PROMPT_VERSION).
//  - recolourRiver: post-processing for tiles drawn before that prompt existed. Inside a
//    soft mask made from the OSM river polygons (not the sea), water-coloured pixels get
//    their hue turned toward green and their value lowered; dark line work, white foam,
//    boats, banks and bridges barely change because the shift scales with how water-like
//    and how saturated a pixel is. Stylized pixels only, no paid calls.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CELL_PX, FRAME_PX } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
export const RIVER = JSON.parse(fs.readFileSync(path.join(here, "river.json"), "utf8"));
export const RIVER_IDS = new Set(RIVER.cells.map((c) => c.id));
export const RIVER_RECOLOUR = "river-teal-v1";

const W = FRAME_PX;
// mask: OSM polygons grown by GROW px (the model's banks are not exactly OSM's), then softened
const GROW = 28, SOFT = 24;
// colour shift: hue toward green, darker, slightly less saturated
const HUE_SHIFT = -14, VALUE = 0.78, SAT = 0.9;

const bbox = (pts) => {
  let a = Infinity, b = Infinity, c = -Infinity, d = -Infinity;
  for (const [x, y] of pts) { if (x < a) a = x; if (y < b) b = y; if (x > c) c = x; if (y > d) d = y; }
  return [a, b, c, d];
};
/** Rings and lines with their bounding boxes and pre-filtered non-horizontal edges. */
export function prepareWater(rings, lines = []) {
  return {
    rings: rings.map((r) => {
      const edges = [];
      for (let k = 0; k + 1 < r.length; k++) {
        const ax = r[k][0], ay = r[k][1], bx = r[k + 1][0], by = r[k + 1][1];
        if (ay === by) continue;
        const yLo = ay < by ? ay : by, yHi = ay < by ? by : ay;
        edges.push([ax, ay, bx, by, yLo, yHi, (bx - ax) / (by - ay)]);
      }
      return { pts: r, box: bbox(r), edges };
    }),
    lines: lines.map((l) => ({ ...l, box: bbox(l.pts) })),
  };
}
const WATER = prepareWater(RIVER.rings_px, RIVER.lines_px || []);

/** Binary mask (Uint8, S x S) of the river polygons and buffered centrelines in the canvas square at (x0, y0). */
export function waterBinary(x0, y0, S, water = WATER) {
  const m = new Uint8Array(S * S);
  // a ring counts when its bounding box overlaps the square, so a square lying entirely
  // inside a wide river or estuary polygon (no vertex nearby) is still filled
  const SHIFT = 4; // 16-row Y buckets
  const nBuckets = (S + (1 << SHIFT) - 1) >> SHIFT;
  const yBuckets = new Array(nBuckets);
  let anyEdge = false;
  const yEnd = y0 + S;
  for (let ri = 0; ri < water.rings.length; ri++) {
    const ring = water.rings[ri];
    const [a, b, c, d] = ring.box;
    if (c < x0 || a > x0 + S || d < y0 || b > yEnd) continue;
    const edges = ring.edges;
    if (edges) {
      for (let k = 0; k < edges.length; k++) {
        const e = edges[k];
        if (e[5] < y0 || e[4] > yEnd) continue;
        const ya = Math.max(0, Math.floor(e[4] - y0 - 0.5));
        const yb = Math.min(S - 1, Math.ceil(e[5] - y0 - 0.5));
        if (ya > yb) continue;
        anyEdge = true;
        const b0 = ya >> SHIFT, b1 = yb >> SHIFT;
        for (let bi = b0; bi <= b1; bi++) {
          let arr = yBuckets[bi];
          if (!arr) { arr = []; yBuckets[bi] = arr; }
          arr.push(e);
        }
      }
    } else {
      const r = ring.pts;
      for (let k = 0; k + 1 < r.length; k++) {
        const ax = r[k][0], ay = r[k][1], bx = r[k + 1][0], by = r[k + 1][1];
        if (ay === by) continue;
        const yLo = ay < by ? ay : by, yHi = ay < by ? by : ay;
        if (yHi < y0 || yLo > yEnd) continue;
        const ya = Math.max(0, Math.floor(yLo - y0 - 0.5));
        const yb = Math.min(S - 1, Math.ceil(yHi - y0 - 0.5));
        if (ya > yb) continue;
        anyEdge = true;
        const e = [ax, ay, bx, by, yLo, yHi, (bx - ax) / (by - ay)];
        const b0 = ya >> SHIFT, b1 = yb >> SHIFT;
        for (let bi = b0; bi <= b1; bi++) {
          let arr = yBuckets[bi];
          if (!arr) { arr = []; yBuckets[bi] = arr; }
          arr.push(e);
        }
      }
    }
  }
  if (anyEdge) {
    const xs = [];
    for (let y = 0; y < S; y++) {
      const active = yBuckets[y >> SHIFT];
      if (!active) continue;
      const Y = y0 + y + 0.5;
      xs.length = 0;
      for (let k = 0; k < active.length; k++) {
        const e = active[k], ay = e[1], by = e[3];
        if ((ay > Y) !== (by > Y)) xs.push(e[0] + (Y - ay) * e[6] - x0);
      }
      if (xs.length < 2) continue;
      xs.sort((a, b) => a - b);
      const row = y * S;
      for (let k = 0; k + 1 < xs.length; k += 2) {
        const a = Math.max(0, Math.ceil(xs[k] - 0.5)), b = Math.min(S - 1, Math.floor(xs[k + 1] - 0.5));
        if (a <= b) m.fill(1, row + a, row + b + 1);
      }
    }
  }
  // narrow rivers and streams: OSM centrelines drawn with their half-width
  for (const ln of water.lines) {
    const hw = ln.half_width_px;
    const [a, b, c, d] = ln.box;
    if (c < x0 - hw || a > x0 + S + hw || d < y0 - hw || b > y0 + S + hw) continue;
    for (let k = 0; k + 1 < ln.pts.length; k++) {
      const [ax, ay] = [ln.pts[k][0] - x0, ln.pts[k][1] - y0], [bx, by] = [ln.pts[k + 1][0] - x0, ln.pts[k + 1][1] - y0];
      const xa = Math.max(0, Math.floor(Math.min(ax, bx) - hw)), xb = Math.min(S - 1, Math.ceil(Math.max(ax, bx) + hw));
      const ya = Math.max(0, Math.floor(Math.min(ay, by) - hw)), yb = Math.min(S - 1, Math.ceil(Math.max(ay, by) + hw));
      if (xa > xb || ya > yb) continue;
      const dx = bx - ax, dy = by - ay, L2 = dx * dx + dy * dy || 1e-9;
      for (let y = ya; y <= yb; y++) for (let x = xa; x <= xb; x++) {
        const t = Math.max(0, Math.min(1, ((x + 0.5 - ax) * dx + (y + 0.5 - ay) * dy) / L2));
        const ex = ax + t * dx - x - 0.5, ey = ay + t * dy - y - 0.5;
        if (ex * ex + ey * ey <= hw * hw) m[y * S + x] = 1;
      }
    }
  }
  return m;
}

/** Binary mask (Uint8, 1024 x 1024) of the river polygons and centrelines in the frame of cell (i, j). */
export function riverPolygonMask(i, j, water = WATER) {
  return waterBinary(i * CELL_PX - W / 2, j * CELL_PX - W / 2, W, water);
}

let _rBlurTmp = new Float32Array(0);
let _rBlurCol = new Float64Array(0);

/** Separable box blur of an S x S image with radius r (edges count as 0). */
function boxBlur(src, r, S = W) {
  const nPx = S * S;
  if (_rBlurTmp.length < nPx) _rBlurTmp = new Float32Array(nPx);
  if (_rBlurCol.length < S) _rBlurCol = new Float64Array(S);
  const tmp = _rBlurTmp, colSum = _rBlurCol;
  const out = new Float32Array(nPx);
  const invN = 1 / (2 * r + 1);
  const xInit = Math.min(r, S);
  const xLeftEnd = Math.min(S, r);
  const xMidEnd = Math.max(xLeftEnd, S - r);
  for (let y = 0; y < S; y++) {
    const ro = y * S;
    let s = 0;
    for (let x = 0; x < xInit; x++) s += src[ro + x];
    for (let x = 0; x < xLeftEnd; x++) {
      if (x + r < S) s += src[ro + x + r];
      tmp[ro + x] = s * invN;
    }
    for (let x = xLeftEnd; x < xMidEnd; x++) {
      s += src[ro + x + r];
      tmp[ro + x] = s * invN;
      s -= src[ro + x - r];
    }
    for (let x = xMidEnd; x < S; x++) {
      tmp[ro + x] = s * invN;
      if (x - r >= 0) s -= src[ro + x - r];
    }
  }
  const yInit = Math.min(r, S);
  colSum.fill(0, 0, S);
  for (let y = 0; y < yInit; y++) {
    const ro = y * S;
    for (let x = 0; x < S; x++) colSum[x] += tmp[ro + x];
  }
  const yTopEnd = Math.min(S, r);
  const yMidEnd = Math.max(yTopEnd, S - r);
  for (let y = 0; y < yTopEnd; y++) {
    const outOff = y * S;
    if (y + r < S) {
      const addOff = (y + r) * S;
      for (let x = 0; x < S; x++) {
        const v = colSum[x] + tmp[addOff + x];
        out[outOff + x] = v * invN;
        colSum[x] = v;
      }
    } else {
      for (let x = 0; x < S; x++) out[outOff + x] = colSum[x] * invN;
    }
  }
  for (let y = yTopEnd; y < yMidEnd; y++) {
    const addOff = (y + r) * S, subOff = (y - r) * S, outOff = y * S;
    for (let x = 0; x < S; x++) {
      const v = colSum[x] + tmp[addOff + x];
      out[outOff + x] = v * invN;
      colSum[x] = v - tmp[subOff + x];
    }
  }
  for (let y = yMidEnd; y < S; y++) {
    const outOff = y * S;
    if (y - r >= 0) {
      const subOff = (y - r) * S;
      for (let x = 0; x < S; x++) {
        const v = colSum[x];
        out[outOff + x] = v * invN;
        colSum[x] = v - tmp[subOff + x];
      }
    } else {
      for (let x = 0; x < S; x++) out[outOff + x] = colSum[x] * invN;
    }
  }
  return out;
}

// Fade: a Gaussian blur (sigma about 35 px, three box passes of radius 35) of the binary
// water mask B, doubled and clamped. It is 1 inside the water and at its edges, and falls
// smoothly to 0 about 100 px outside them, so where the river polygon ends at the coast the
// teal fades into the sea instead of stopping. Continuous by construction; no geometry tests.
const FADE_R = 35, FADE_GAIN = 2, MARGIN = 3 * FADE_R + GROW + SOFT + 8;

/** Soft mask (0..1) of river water in the frame of cell (i, j): grown water mask x fade. */
export function riverMask(i, j, water = WATER) {
  const S = W + 2 * MARGIN, X0 = i * CELL_PX - W / 2 - MARGIN, Y0 = j * CELL_PX - W / 2 - MARGIN;
  const B = waterBinary(X0, Y0, S, water);
  if (!B.some(Boolean)) return null;
  // grown water mask: B dilated by GROW px (the model's banks are not exactly OSM's), softened
  const dil = boxBlur(B, GROW, S);
  const g = new Float32Array(S * S);
  for (let q = 0; q < S * S; q++) g[q] = dil[q] > 0.001 ? 1 : 0;
  const grown = boxBlur(g, SOFT, S);
  let fade = Float32Array.from(B);
  for (let k = 0; k < 3; k++) fade = boxBlur(fade, FADE_R, S);
  const m = new Float32Array(W * W);
  let any = false;
  for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) {
    const Q = (y + MARGIN) * S + x + MARGIN;
    const v = grown[Q] * Math.min(1, FADE_GAIN * fade[Q]);
    m[y * W + x] = v;
    if (v > 0.002) any = true;
  }
  return any ? m : null;
}

function rgb2hsv(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  let h = 0;
  if (d) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [(h * 60 + 360) % 360, mx ? d / mx : 0, mx];
}
function hsv2rgb(h, s, v) {
  const c = v * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = v - c;
  const [r, g, b] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  return [r + m, g + m, b + m];
}

/**
 * Recolour river water in frame `px` (raw RGB, 1024 x 1024) of cell (i, j). Returns
 * { px, changed_share } (a new buffer), or null when the frame has no river.
 */
export function recolourRiver(i, j, px) {
  const mask = riverMask(i, j);
  if (!mask) return null;
  const out = Uint8Array.from(px);
  let changed = 0;
  for (let q = 0; q < W * W; q++) {
    const m = mask[q];
    if (m <= 0.002) continue;
    const r = px[q * 3], g = px[q * 3 + 1], b = px[q * 3 + 2];
    const [h, s, v] = rgb2hsv(r, g, b);
    // water-like: hue in the cyan-blue band, saturated enough; ramps soften the edges
    const hueW = h < 150 || h > 225 ? 0 : Math.min(1, (h - 150) / 15, (225 - h) / 15);
    const satW = Math.min(1, Math.max(0, (s - 0.18) / 0.15));
    const w = m * hueW * satW;
    if (w <= 0.002) continue;
    const [nr, ng, nb] = hsv2rgb((h + HUE_SHIFT + 360) % 360, s * SAT, v * VALUE);
    out[q * 3] = Math.round(r + (nr - r) * w);
    out[q * 3 + 1] = Math.round(g + (ng - g) * w);
    out[q * 3 + 2] = Math.round(b + (nb - b) * w);
    if (w > 0.5) changed++;
  }
  return { px: out, changed_share: +(changed / (W * W)).toFixed(3) };
}
