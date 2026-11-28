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
/** Rings and lines with their bounding boxes, for culling by box overlap (not by vertex). */
export function prepareWater(rings, lines = []) {
  return { rings: rings.map((r) => ({ pts: r, box: bbox(r) })), lines: lines.map((l) => ({ ...l, box: bbox(l.pts) })) };
}
const WATER = prepareWater(RIVER.rings_px, RIVER.lines_px || []);

/** Binary mask (Uint8, 1024 x 1024) of the river polygons and centrelines in the frame of cell (i, j). */
export function riverPolygonMask(i, j, water = WATER) {
  const x0 = i * CELL_PX - W / 2, y0 = j * CELL_PX - W / 2;
  const m = new Uint8Array(W * W);
  // a ring counts when its bounding box overlaps the frame, so a frame lying entirely
  // inside a wide river or estuary polygon (no vertex nearby) is still filled
  const rings = water.rings.filter(({ box: [a, b, c, d] }) => c >= x0 && a <= x0 + W && d >= y0 && b <= y0 + W).map((r) => r.pts);
  const xs = [];
  for (let y = 0; y < W; y++) {
    const Y = y0 + y + 0.5;
    xs.length = 0;
    for (const r of rings) for (let k = 0; k + 1 < r.length; k++) {
      const [ax, ay] = r[k], [bx, by] = r[k + 1];
      if ((ay > Y) !== (by > Y)) xs.push(ax + ((Y - ay) * (bx - ax)) / (by - ay) - x0);
    }
    xs.sort((a, b) => a - b);
    for (let k = 0; k + 1 < xs.length; k += 2) {
      const a = Math.max(0, Math.ceil(xs[k] - 0.5)), b = Math.min(W - 1, Math.floor(xs[k + 1] - 0.5));
      for (let x = a; x <= b; x++) m[y * W + x] = 1;
    }
  }
  // narrow rivers and streams: OSM centrelines drawn with their half-width
  for (const ln of water.lines) {
    const hw = ln.half_width_px;
    const [a, b, c, d] = ln.box;
    if (c < x0 - hw || a > x0 + W + hw || d < y0 - hw || b > y0 + W + hw) continue;
    for (let k = 0; k + 1 < ln.pts.length; k++) {
      const [ax, ay] = [ln.pts[k][0] - x0, ln.pts[k][1] - y0], [bx, by] = [ln.pts[k + 1][0] - x0, ln.pts[k + 1][1] - y0];
      const xa = Math.max(0, Math.floor(Math.min(ax, bx) - hw)), xb = Math.min(W - 1, Math.ceil(Math.max(ax, bx) + hw));
      const ya = Math.max(0, Math.floor(Math.min(ay, by) - hw)), yb = Math.min(W - 1, Math.ceil(Math.max(ay, by) + hw));
      if (xa > xb || ya > yb) continue;
      const dx = bx - ax, dy = by - ay, L2 = dx * dx + dy * dy || 1e-9;
      for (let y = ya; y <= yb; y++) for (let x = xa; x <= xb; x++) {
        const t = Math.max(0, Math.min(1, ((x + 0.5 - ax) * dx + (y + 0.5 - ay) * dy) / L2));
        const ex = ax + t * dx - x - 0.5, ey = ay + t * dy - y - 0.5;
        if (ex * ex + ey * ey <= hw * hw) m[y * W + x] = 1;
      }
    }
  }
  return m;
}

function boxBlur(src, r) {
  const tmp = new Float32Array(W * W), out = new Float32Array(W * W), n = 2 * r + 1;
  for (let y = 0; y < W; y++) { let s = 0; for (let x = -r; x < W + r; x++) {
    if (x + r < W && x + r >= 0) s += src[y * W + x + r];
    if (x - r - 1 >= 0 && x - r - 1 < W) s -= src[y * W + x - r - 1];
    if (x >= 0 && x < W) tmp[y * W + x] = s / n;
  } }
  for (let x = 0; x < W; x++) { let s = 0; for (let y = -r; y < W + r; y++) {
    if (y + r < W && y + r >= 0) s += tmp[(y + r) * W + x];
    if (y - r - 1 >= 0 && y - r - 1 < W) s -= tmp[(y - r - 1) * W + x];
    if (y >= 0 && y < W) out[y * W + x] = s / n;
  } }
  return out;
}

// River mouth: where the river polygon meets the coastline (river.json mouth_px), the
// recolour fades across a MOUTH_IN + MOUTH_OUT px band (0.5 on the line) instead of
// ending at the polygon's edge, so the teal blends into the sea's colour.
const MOUTH_IN = 48, MOUTH_OUT = 56, SEA_KEEP = GROW + 3 * SOFT + 32;
const smooth01 = (t) => { const x = Math.max(0, Math.min(1, t)); return x * x * (3 - 2 * x); };

/** Soft mask (0..1) of river water in the frame of cell (i, j). */
export function riverMask(i, j) {
  const bin = riverPolygonMask(i, j);
  if (!bin.some(Boolean)) return null;
  const grown = boxBlur(bin, GROW);
  const g = new Float32Array(W * W);
  for (let q = 0; q < W * W; q++) g[q] = grown[q] > 0.001 ? 1 : 0;
  const m = boxBlur(g, SOFT);
  const f = mouthFactor(i, j);
  for (let q = 0; q < W * W; q++) m[q] *= f[q];
  return m;
}

/**
 * Fade factor (0..1) across the river mouth for the frame of cell (i, j): 0.5 on the mouth
 * line, 1 at MOUTH_IN px inland, 0 at MOUTH_OUT px seaward. It is computed from the signed
 * perpendicular distance to each nearby mouth segment's supporting line (mouth_px are
 * oriented with the river on the positive side), blended between segments by inverse
 * distance, so it has no step at segment joints or past the ends of the chain. Far from
 * the mouth (Euclidean distance FADE_FROM..SEA_KEEP px) it returns smoothly to 1.
 */
export function mouthFactor(i, j, mouth = RIVER.mouth_px || []) {
  const x0 = i * CELL_PX - W / 2, y0 = j * CELL_PX - W / 2, R = SEA_KEEP, FADE_FROM = SEA_KEEP - 32;
  const sw = new Float32Array(W * W), ws = new Float32Array(W * W); // sum of w * s, sum of w
  const dmin = new Float32Array(W * W).fill(Infinity);
  for (const [ax0, ay0, bx0, by0] of mouth) {
    const ax = ax0 - x0, ay = ay0 - y0, bx = bx0 - x0, by = by0 - y0;
    const xa = Math.max(0, Math.floor(Math.min(ax, bx) - R)), xb = Math.min(W - 1, Math.ceil(Math.max(ax, bx) + R));
    const ya = Math.max(0, Math.floor(Math.min(ay, by) - R)), yb = Math.min(W - 1, Math.ceil(Math.max(ay, by) + R));
    if (xa > xb || ya > yb) continue;
    const dx = bx - ax, dy = by - ay, L2 = dx * dx + dy * dy || 1e-9, L = Math.sqrt(L2);
    for (let y = ya; y <= yb; y++) for (let x = xa; x <= xb; x++) {
      const px = x + 0.5 - ax, py = y + 0.5 - ay;
      const t = Math.max(0, Math.min(1, (px * dx + py * dy) / L2));
      const d = Math.hypot(ax + t * dx - x - 0.5, ay + t * dy - y - 0.5);
      if (d >= R) continue;
      // signed perpendicular distance to the segment's line, positive on the river side
      // (y points down, so the river side has a negative screen-space cross product)
      const sPerp = -(dx * py - dy * px) / L;
      // inverse-distance weight that tapers to 0 at R, so a segment leaving the range
      // does not make the blend step
      const w = (1 - smooth01((d - (R - 48)) / 48)) / ((d + 4) * (d + 4)), q = y * W + x;
      if (w <= 0) continue;
      sw[q] += w * sPerp; ws[q] += w;
      if (d < dmin[q]) dmin[q] = d;
    }
  }
  const f = new Float32Array(W * W).fill(1);
  for (let q = 0; q < W * W; q++) {
    if (!ws[q]) continue;
    const sgn = sw[q] / ws[q];
    // inland: 0.5 -> 1 over MOUTH_IN; seaward: 0.5 -> 0 over MOUTH_OUT
    const v = sgn >= 0 ? 0.5 + 0.5 * smooth01(sgn / MOUTH_IN) : 0.5 - 0.5 * smooth01(-sgn / MOUTH_OUT);
    const g = smooth01((dmin[q] - FADE_FROM) / (R - FADE_FROM)); // back to 1 far from the mouth
    f[q] = v + (1 - v) * g;
  }
  return f;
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
