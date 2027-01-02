// Water from OSM, not from the model (#138). For every model-drawn cell whose core
// reaches OSM water (sea seaward of the coastline, river and estuary polygons), the
// stitcher composites procedural water (sea.mjs: the open-sea palette and swell, or the
// darker green-teal river variant) over the pixels OSM says are water, after every model
// tile is placed and before the open-sea cells:
//
//  - far zone: beyond FAR_M px from OSM land (32 m at sea, 5 m in a river), the water is
//    always procedural, feathered over FAR_F px. This removes invented islands, houses,
//    cliffs and smears offshore wherever they are.
//  - near zone (sea only): between the coastline and the far zone the model's beach and
//    surf are kept, and only "foreign" pixels (roofs, vegetation, rock, dark blotches,
//    anything that is not water, surf or sand) are replaced, dilated so whole objects go.
//    Small objects standing on drawn sand (umbrellas) are kept (#149).
//    OSM's coastline here lies 30 to 70 m seaward of the waterline the model drew, so the
//    model's beach stays the beach.
//  - sea cells (#165): a cell whose core is at least SEA_CELL_SHARE OSM sea has no beach of
//    its own (the real coast is at or above its top edge), so whatever the model drew there
//    seaward of the coastline (a second, invented coast: beach, houses, a dark band) is
//    replaced like the far zone. The per-cell factor is feathered over SEA_CELL_F px across
//    cell edges, so neighbouring cores agree (owner screenshot 2026-11-29, x-28_y2/x-27_y2).
//  - bridges (#165): over OSM bridges (bridges.json, bridge=* highway ways projected at the
//    deck height) the drawing is kept, within the road half-width plus BRIDGE_PAD px, feathered
//    over BRIDGE_F px, so procedural water never washes a real bridge out.
//  - rivers: grey and white structures (bridges, boats, piers) in the river are kept.
//  - the boundary is feathered everywhere and the sea fades into the river colour over
//    about 80 px where a river polygon meets the coastline.
//
// Seam-consistent: every input is a function of canvas coordinates (OSM masks, distances
// and blurs computed on a padded window, procedural water, one shared tint field per
// water kind) and the "foreign" classification is taken from the canvas before any
// composite is written, so neighbouring cores agree on their shared edges. Deterministic
// and free: OSM data and stylized pixels only, no Google, no xAI.
// Map data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CELL_PX, lonlatToPx } from "./grid.mjs";
import { seaBinary, riverBinary, chamfer, boxBlur } from "./osmwater.mjs";
import { beachLine, sandColourInto, sandZoneInto, swellOriginFromLine } from "./beach.mjs";
import { RIVER } from "./river.mjs";
import { coastPy, riverPixelInto, seaPixelInto, waterColourInto } from "./sea.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
export const OSM_WATER_MODEL = "osm-water-v6";
export const SEA_FAR_M = 128, SEA_FAR_F = 96; // px from OSM land: procedural water from 128 px, fully from 224 px
export const RIVER_FAR_M = 20, RIVER_FAR_F = 24;
export const SEA_CELL_SHARE = 0.75, SEA_CELL_F = 48;
export const BRIDGE_PAD = 24, BRIDGE_F = 6;
const BRIDGES = JSON.parse(fs.readFileSync(path.join(here, "bridges.json"), "utf8")).lines_px.map((ln) => {
  let a = Infinity, b = Infinity, c = -Infinity, d = -Infinity;
  for (const [x, y] of ln.pts) { if (x < a) a = x; if (y < b) b = y; if (x > c) c = x; if (y > d) d = y; }
  return { ...ln, box: [a, b, c, d] };
});
/** Soft mask (0..1, S x S) of OSM bridge decks around canvas (X0, Y0). */
export function bridgeMask(X0, Y0, S) {
  let m = null;
  for (const ln of BRIDGES) {
    const r = ln.half_width_px + BRIDGE_PAD;
    const [ba, bb, bc, bd] = ln.box;
    if (bc < X0 - r || ba > X0 + S + r || bd < Y0 - r || bb > Y0 + S + r) continue;
    for (let k = 0; k + 1 < ln.pts.length; k++) {
      const [ax, ay] = ln.pts[k], [bx, by] = ln.pts[k + 1];
      const x0 = Math.max(0, Math.floor(Math.min(ax, bx) - r - X0)), x1 = Math.min(S - 1, Math.ceil(Math.max(ax, bx) + r - X0));
      const y0 = Math.max(0, Math.floor(Math.min(ay, by) - r - Y0)), y1 = Math.min(S - 1, Math.ceil(Math.max(ay, by) + r - Y0));
      if (x0 > x1 || y0 > y1) continue;
      const dx = bx - ax, dy = by - ay, L2 = dx * dx + dy * dy || 1;
      for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
        const px = X0 + x + 0.5, py = Y0 + y + 0.5;
        const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / L2));
        const ex = px - ax - t * dx, ey = py - ay - t * dy;
        if (ex * ex + ey * ey <= r * r) {
          if (!m) m = new Float32Array(S * S);
          m[y * S + x] = 1;
        }
      }
    }
  }
  return m ? boxBlur(m, S, S, BRIDGE_F) : null;
}
const NEAR_RAMP = 16, FOREIGN_GROW = 8, FOREIGN_SOFT = 4, RIVER_FADE = 40;
const PAD = 256; // >= SEA_FAR_M + SEA_FAR_F and every blur radius: values inside the core do not depend on the window
const C = CELL_PX, H = C / 2;

const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
const smooth01 = (t) => { const x = clamp(t, 0, 1); return x * x * (3 - 2 * x); };
const luma = (r, g, b) => 0.299 * r + 0.587 * g + 0.114 * b;

// Lazy spatial indices for fast exact cellSeaShare & isCellWet without modifying osmwater.mjs/river.mjs.
let COAST_BUCKETS = null;
function coastBuckets() {
  if (COAST_BUCKETS) return COAST_BUCKETS;
  const buckets = new Map();
  const f = path.join(here, "..", "tools", "grid", "cache", "overpass1.json");
  for (const e of JSON.parse(fs.readFileSync(f, "utf8")).elements) {
    if (e.type !== "way" || e.tags?.natural !== "coastline" || !e.geometry) continue;
    const pts = e.geometry.map((g) => lonlatToPx(g.lon, g.lat, 0));
    for (let k = 0; k + 1 < pts.length; k++) {
      const ax = pts[k][0], ay = pts[k][1], bx = pts[k + 1][0], by = pts[k + 1][1];
      if (ax === bx) continue;
      const b0 = Math.floor((Math.min(ax, bx) + H) / C), b1 = Math.floor((Math.max(ax, bx) + H) / C);
      const seg = [ax, ay, bx, by];
      for (let b = b0; b <= b1; b++) {
        let arr = buckets.get(b);
        if (!arr) { arr = []; buckets.set(b, arr); }
        arr.push(seg);
      }
    }
  }
  return (COAST_BUCKETS = buckets);
}
let RIVER_RINGS_BOXED = null;
function riverRingsBoxed() {
  if (RIVER_RINGS_BOXED) return RIVER_RINGS_BOXED;
  return (RIVER_RINGS_BOXED = RIVER.rings_px.map((pts) => {
    let a = Infinity, b = Infinity, c = -Infinity, d = -Infinity;
    for (const [x, y] of pts) { if (x < a) a = x; if (y < b) b = y; if (x > c) c = x; if (y > d) d = y; }
    return { pts, box: [a, b, c, d] };
  }));
}

// ---------------- colour classes (stylized pixels) ----------------
export const isWater = (r, g, b) => b > r + 25 && g > r + 10 && r + g + b < 600;
export const isSurf = (r, g, b) => r + g + b >= 540 && b >= r - 25; // white or pinkish foam, not sand
export const isSand = (r, g, b) => r >= g && g >= b - 4 && r - b > 28 && r > 150 && luma(r, g, b) > 140;
/** Beach sand for the "stands on sand" test: not the terracotta and tan roofs isSand also takes. */
export const isBeach = (r, g, b) => isSand(r, g, b) && g > 0.74 * r;
/** Dark or saturated green of real plants (not the pale green of ghost trees on sand, nor green-teal sea, which has more blue than red). */
export const isLeaf = (r, g, b) => g > r + 18 && g > b + 40 && r > b + 8 && r < 150;
/** Drawn sea, surf or murky shallows, for filling a gap in the beach (#217); never vegetation. */
export const isShallows = (r, g, b) => isWater(r, g, b) || isSurf(r, g, b) || (!isBeach(r, g, b) && r < 200 && g < r + 14 && g > 0.8 * r && r - b > 18 && r - b < 75 && luma(r, g, b) > 95);
export const isDark = (r, g, b) => luma(r, g, b) < 55;
/** Black or near-black and neutral: smears and holes, not the dark green of forest shade. */
export function isBlack(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
  return mx < 34 || (luma(r, g, b) < 48 && mx - mn < 16);
}
/** Neither water, surf nor beach sand (or a dark blotch): roofs, vegetation, rock, smears. */
export const isForeign = (r, g, b) => isDark(r, g, b) || !(isWater(r, g, b) || isSurf(r, g, b) || isSand(r, g, b));
/** Grey or white structure (bridge deck, boat, pier) that a river composite keeps. */
export function isStructure(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b);
  return mx > 0 && (mx - mn) / mx < 0.16 && luma(r, g, b) > 95;
}

// ---------------- OSM water of a cell ----------------
const seaShareCache = new Map();
/** Share of the core of cell (i, j) that is OSM sea (sampled every 8 px). */
export function cellSeaShare(i, j) {
  const key = `${i},${j}`;
  const cached = seaShareCache.get(key);
  if (cached !== undefined) return cached;
  const near = coastBuckets().get(i);
  if (!near || !near.length) {
    seaShareCache.set(key, 1);
    return 1;
  }
  const X0 = i * C - H, Y0 = j * C - H;
  const ys = [];
  let n = 0;
  for (let x = 0; x < C; x += 8) {
    const X = X0 + x + 0.5;
    ys.length = 0;
    for (let s = 0; s < near.length; s++) {
      const seg = near[s], ax = seg[0], bx = seg[2];
      if ((ax > X) !== (bx > X)) ys.push(seg[1] + ((X - ax) * (seg[3] - seg[1])) / (bx - ax));
    }
    if (!ys.length) {
      n += C / 8;
      continue;
    }
    ys.sort((a, b) => a - b);
    let k = ys.length, sea = true;
    for (let y = C - 8; y >= 0; y -= 8) {
      const Y = Y0 + y + 0.5;
      while (k > 0 && ys[k - 1] > Y) { k--; sea = !sea; }
      if (sea) n++;
    }
  }
  const v = (n * 64) / (C * C);
  seaShareCache.set(key, v);
  return v;
}

/** Fast exact check matching `!!cellWater(i, j)` without chamfer, boxBlur, or 1408x1408 allocations. */
export function isCellWet(i, j) {
  const X0 = i * C - H, Y0 = j * C - H;
  for (let x = 0; x < C; x++) {
    const l = beachLine(X0 + x);
    if (l && l.y - l.fill - 60 < Y0 + C && l.y + 1000 > Y0) return true;
  }
  const near = coastBuckets().get(i);
  if (!near || !near.length) return true;
  const ys = [];
  for (let x = 0; x < C; x += 4) {
    const X = X0 + x + 0.5;
    ys.length = 0;
    for (let s = 0; s < near.length; s++) {
      const seg = near[s], ax = seg[0], bx = seg[2];
      if ((ax > X) !== (bx > X)) ys.push(seg[1] + ((X - ax) * (seg[3] - seg[1])) / (bx - ax));
    }
    if (!ys.length) return true;
    ys.sort((a, b) => a - b);
    let k = ys.length, sea = true;
    for (let y = C - 4; y >= 0; y -= 4) {
      const Y = Y0 + y + 0.5;
      while (k > 0 && ys[k - 1] > Y) { k--; sea = !sea; }
      if (sea) return true;
    }
  }
  const allRings = riverRingsBoxed();
  const rings = [];
  for (let r = 0; r < allRings.length; r++) {
    const rb = allRings[r], [a, b, c, d] = rb.box;
    if (c >= X0 && a <= X0 + C && d >= Y0 && b <= Y0 + C) rings.push(rb.pts);
  }
  if (!rings.length) return false;
  const xs = [];
  for (let y = 0; y < C; y += 4) {
    const Y = Y0 + y + 0.5;
    xs.length = 0;
    for (let ri = 0; ri < rings.length; ri++) {
      const pts = rings[ri];
      for (let k = 0; k + 1 < pts.length; k++) {
        const ax = pts[k][0], ay = pts[k][1], bx = pts[k + 1][0], by = pts[k + 1][1];
        if ((ay > Y) !== (by > Y)) xs.push(ax + ((Y - ay) * (bx - ax)) / (by - ay) - X0);
      }
    }
    if (!xs.length) continue;
    xs.sort((a, b) => a - b);
    for (let k = 0; k + 1 < xs.length; k += 2) {
      const a = Math.max(0, Math.ceil(xs[k] - 0.5)), b = Math.min(C - 4, Math.floor(xs[k + 1] - 0.5));
      if (((a + 3) & ~3) <= b) return true;
    }
  }
  return false;
}

/**
 * OSM water around the core of cell (i, j), on the core plus PAD px: sea, river (polygons,
 * not the sea), distance into the water from OSM land, riverness (0 sea .. 1 river).
 */
export function cellWater(i, j) {
  const S = C + 2 * PAD, X0 = i * C - H - PAD, Y0 = j * C - H - PAD;
  const sea = seaBinary(X0, Y0, S, S), riv = riverBinary(X0, Y0, S);
  const water = new Uint8Array(S * S);
  let coreWater = 0, anyRiv = false, anyWater = false;
  for (let q = 0; q < S * S; q++) {
    if (sea[q]) riv[q] = 0;
    else if (riv[q]) anyRiv = true;
    const w = sea[q] | riv[q];
    water[q] = w;
    if (w) anyWater = true;
  }
  // on the beach stretches the sea starts at the one beach line (#217)
  const beach = new Array(S).fill(null);
  let beachCore = false;
  for (let x = 0; x < S; x++) {
    const l = beachLine(X0 + x);
    if (!l) continue;
    beach[x] = l;
    if (x >= PAD && x < PAD + C && l.y - l.fill - 60 < Y0 + PAD + C && l.y + 1000 > Y0 + PAD) beachCore = true;
  }
  for (let y = PAD; y < PAD + C; y += 4) for (let x = PAD; x < PAD + C; x += 4) coreWater += water[y * S + x];
  if (!coreWater && !beachCore) return null;
  const dist = anyWater ? chamfer(water, S, S, PAD) : new Float32Array(S * S);
  let rv;
  if (anyRiv) {
    rv = Float32Array.from(riv);
    rv = boxBlur(boxBlur(rv, S, S, RIVER_FADE), S, S, RIVER_FADE);
    for (let q = 0; q < S * S; q++) rv[q] = riv[q] ? 1 : Math.min(1, 2 * rv[q]);
  } else {
    rv = new Float32Array(S * S);
  }
  // sea-cell factor: hoist the 3x3 cell flags once instead of 1.98M Map.get + template strings
  const f00 = cellSeaShare(i - 1, j - 1) >= SEA_CELL_SHARE ? 1 : 0;
  const f01 = cellSeaShare(i, j - 1) >= SEA_CELL_SHARE ? 1 : 0;
  const f02 = cellSeaShare(i + 1, j - 1) >= SEA_CELL_SHARE ? 1 : 0;
  const f10 = cellSeaShare(i - 1, j) >= SEA_CELL_SHARE ? 1 : 0;
  const f11 = cellSeaShare(i, j) >= SEA_CELL_SHARE ? 1 : 0;
  const f12 = cellSeaShare(i + 1, j) >= SEA_CELL_SHARE ? 1 : 0;
  const f20 = cellSeaShare(i - 1, j + 1) >= SEA_CELL_SHARE ? 1 : 0;
  const f21 = cellSeaShare(i, j + 1) >= SEA_CELL_SHARE ? 1 : 0;
  const f22 = cellSeaShare(i + 1, j + 1) >= SEA_CELL_SHARE ? 1 : 0;
  const anySeaCell = f00 | f01 | f02 | f10 | f11 | f12 | f20 | f21 | f22;
  const allSeaCell = f00 & f01 & f02 & f10 & f11 & f12 & f20 & f21 & f22;
  let seaCell = null;
  if (allSeaCell) {
    seaCell = new Float32Array(S * S).fill(1);
  } else if (anySeaCell) {
    seaCell = new Float32Array(S * S);
    const fillBand = (y0, y1, a, b, c) => {
      for (let y = y0; y < y1; y++) {
        const off = y * S;
        if (a) seaCell.fill(1, off, off + PAD);
        if (b) seaCell.fill(1, off + PAD, off + PAD + C);
        if (c) seaCell.fill(1, off + PAD + C, off + S);
      }
    };
    fillBand(0, PAD, f00, f01, f02);
    fillBand(PAD, PAD + C, f10, f11, f12);
    fillBand(PAD + C, S, f20, f21, f22);
    // full strength inside a sea cell, fading only into the neighbouring cell over SEA_CELL_F px
    const edge = boxBlur(seaCell, S, S, SEA_CELL_F, 0);
    for (let q = 0; q < S * S; q++) seaCell[q] = seaCell[q] ? 1 : Math.min(1, 2 * edge[q]);
  }
  return { S, X0, Y0, sea, riv, water, dist, river: rv, seaCell, beach: beachCore ? beach : null, bridge: bridgeMask(X0, Y0, S), coreWaterShare: (coreWater * 16) / (C * C) };
}

/** Composite weight of procedural water at window pixel q, given foreign (0..1) and structure (0..1). */
export function waterWeight(w, q, foreign, structure) {
  if (!w.water[q]) return 0;
  const d = w.dist[q], r = w.river[q];
  const m = SEA_FAR_M + (RIVER_FAR_M - SEA_FAR_M) * r, f = SEA_FAR_F + (RIVER_FAR_F - SEA_FAR_F) * r;
  const far = smooth01((d - m) / f);
  const near = smooth01(d / NEAR_RAMP) * Math.max(foreign, w.seaCell ? w.seaCell[q] : 0) * (1 - r);
  return Math.max(far, near) * (1 - r * structure) * (w.bridge ? 1 - w.bridge[q] : 1);
}

/**
 * Raw classification (Uint8, 896 x 896) of the core of cell (i, j) on the canvas: bit 1
 * "foreign" (not water, surf or sand, or a dark blotch, or dark line work: a pixel much
 * darker than its 13 px neighbourhood, which is how the style draws outlines of houses
 * and rocks; open water has none), bit 2 grey or white structure, bit 3 sand, bit 4 shallows, bit 5 plants.
 */
export const LINE_R = 6;
const LINE_DROP = 38;
export function classifyCoreFromBuffers(rgb, filled) {
  const M = LINE_R, WS = C + 2 * M;
  const L = new Float32Array(WS * WS);
  for (let q = 0; q < WS * WS; q++) L[q] = luma(rgb[q * 3], rgb[q * 3 + 1], rgb[q * 3 + 2]);
  const mean = boxBlur(L, WS, WS, LINE_R);
  const f = new Uint8Array(C * C);
  for (let y = 0; y < C; y++) for (let x = 0; x < C; x++) {
    const Q = (y + M) * WS + x + M;
    if (!filled[Q]) continue;
    const r = rgb[Q * 3], g = rgb[Q * 3 + 1], b = rgb[Q * 3 + 2];
    let v = isForeign(r, g, b) || (L[Q] < 150 && L[Q] < mean[Q] - LINE_DROP) ? 1 : 0;
    if (isStructure(r, g, b)) v |= 2;
    if (isBeach(r, g, b)) v |= 4;
    if (isShallows(r, g, b)) v |= 8;
    if (isLeaf(r, g, b)) v |= 16;
    f[y * C + x] = v;
  }
  return f;
}
export function classifyCore(canvas, i, j) {
  const M = LINE_R, WS = C + 2 * M;
  const { rgb, filled } = canvas.read(i * C - H - M, j * C - H - M, WS, WS);
  return classifyCoreFromBuffers(rgb, filled);
}

/** Radius (px) of the neighbourhood that decides whether an object stands on sand. */
const SAND_R = 40;
/** Radius (px) over which an object's own size is judged: 10 m across. */
const OBJECT_R = 20;
/** Canvas px around a core that its water composite reads. */
export const WATER_MARGIN = FOREIGN_GROW + FOREIGN_SOFT + SAND_R + 2;
const COMP_WS = C + 2 * WATER_MARGIN;
let ZERO_COMP_WS = null;
const zeroCompWs = () => (ZERO_COMP_WS ??= new Float32Array(COMP_WS * COMP_WS));

/** Build packed (WS x WS) classification + filled-bit (0x80) window with hoisted 3x3 cell lookups. */
export function buildCompositeClasses(Cv, filled, i, j, classes, cellIdOf) {
  const G = WATER_MARGIN, WS = COMP_WS;
  const vBuf = new Uint8Array(WS * WS);
  const nbCls = [
    classes.get(cellIdOf(i - 1, j - 1)) || null,
    classes.get(cellIdOf(i, j - 1)) || null,
    classes.get(cellIdOf(i + 1, j - 1)) || null,
    classes.get(cellIdOf(i - 1, j)) || null,
    classes.get(cellIdOf(i, j)) || null,
    classes.get(cellIdOf(i + 1, j)) || null,
    classes.get(cellIdOf(i - 1, j + 1)) || null,
    classes.get(cellIdOf(i, j + 1)) || null,
    classes.get(cellIdOf(i + 1, j + 1)) || null,
  ];
  const classifySpan = (y, x0, x1, cls, cxOff, cy) => {
    const rowOff = y * WS;
    if (cls) {
      const cRow = cy * C + cxOff - x0;
      for (let x = x0; x < x1; x++) {
        const q = rowOff + x;
        vBuf[q] = cls[cRow + x] | (filled[q] ? 128 : 0);
      }
    } else {
      for (let x = x0; x < x1; x++) {
        const q = rowOff + x;
        if (!filled[q]) continue;
        const r = Cv[q * 3], g = Cv[q * 3 + 1], b = Cv[q * 3 + 2];
        const v = (isForeign(r, g, b) ? 1 : 0) | (isStructure(r, g, b) ? 2 : 0) | (isBeach(r, g, b) ? 4 : 0) | (isShallows(r, g, b) ? 8 : 0) | (isLeaf(r, g, b) ? 16 : 0);
        vBuf[q] = v | 128;
      }
    }
  };
  for (let y = 0; y < WS; y++) {
    const rIdx = y < G ? 0 : y < G + C ? 1 : 2;
    const cy = y < G ? C - G + y : y < G + C ? y - G : y - G - C;
    classifySpan(y, 0, G, nbCls[rIdx * 3], C - G, cy);
    classifySpan(y, G, G + C, nbCls[rIdx * 3 + 1], 0, cy);
    classifySpan(y, G + C, WS, nbCls[rIdx * 3 + 2], 0, cy);
  }
  return vBuf;
}

/** Extract the C x C core RGB from a (WS x WS) composite read window. */
export function extractCompositeCoreRgb(Cv) {
  const G = WATER_MARGIN, WS = COMP_WS;
  const out = new Uint8Array(C * C * 3);
  for (let y = 0; y < C; y++) {
    const src = ((y + G) * WS + G) * 3;
    out.set(Cv.subarray(src, src + C * 3), y * C * 3);
  }
  return out;
}

/** Pure buffer-based water composite for cell (i, j); called by compositeWater and workers. */
export function compositeWaterFromBuffers({ i, j, vBuf, coreRgb, seaTint = null, riverTint = null }) {
  const w = cellWater(i, j);
  if (!w) return null;
  const { S } = w;
  const G = WATER_MARGIN, WS = COMP_WS;
  const fRaw = new Float32Array(WS * WS), sRaw = new Float32Array(WS * WS);
  const leafRaw = new Float32Array(WS * WS), shallow = new Float32Array(WS * WS), sand = new Float32Array(WS * WS), open = new Float32Array(WS * WS);
  let anyForeign = false, anyStruct = false, anyLeaf = false, anyShallow = false, anySand = false, anyOpen = false;
  for (let q = 0; q < WS * WS; q++) {
    const vf = vBuf[q], v = vf & 31, isF = vf & 128;
    if (v & 1) { fRaw[q] = 1; anyForeign = true; }
    if (v & 2) { sRaw[q] = 1; anyStruct = true; }
    if (v & 8) { shallow[q] = 1; anyShallow = true; }
    if (v & 16) { leafRaw[q] = 1; anyLeaf = true; }
    if (isF && !(v & 1)) {
      open[q] = 1; anyOpen = true;
      if (v & 4) { sand[q] = 1; anySand = true; }
    }
  }
  let foreign;
  if (anyForeign) {
    const grown = boxBlur(fRaw, WS, WS, FOREIGN_GROW);
    for (let q = 0; q < WS * WS; q++) grown[q] = grown[q] > 0.12 ? 1 : 0;
    foreign = boxBlur(grown, WS, WS, FOREIGN_SOFT);
    const sandNear = anySand ? boxBlur(sand, WS, WS, SAND_R) : zeroCompWs();
    const openNear = anyOpen ? boxBlur(open, WS, WS, SAND_R) : zeroCompWs();
    const crowd = boxBlur(fRaw, WS, WS, OBJECT_R);
    for (let q = 0; q < WS * WS; q++) foreign[q] *= 1 - smooth01((sandNear[q] / (openNear[q] + 0.05) - 0.55) / 0.3) * (1 - smooth01((crowd[q] - 0.35) / 0.15));
  } else {
    foreign = zeroCompWs();
  }
  const structure = anyStruct ? boxBlur(sRaw, WS, WS, 1) : zeroCompWs();
  const gap = w.beach ? (anyShallow ? boxBlur(shallow, WS, WS, 24) : zeroCompWs()) : null;
  const own = w.beach ? (anyShallow ? boxBlur(shallow, WS, WS, 2) : zeroCompWs()) : null;
  const leaf = w.beach ? (anyLeaf ? boxBlur(leafRaw, WS, WS, 20) : zeroCompWs()) : null;
  const dry = w.beach ? (anySand ? boxBlur(sand, WS, WS, 3) : zeroCompWs()) : null;

  const out = Uint8Array.from(coreRgb);
  const cx0 = i * C - H, cy0 = j * C - H;
  const coastY = new Float64Array(C);
  const bls = new Array(C);
  for (let x = 0; x < C; x++) {
    const X = cx0 + x;
    coastY[x] = coastPy(X);
    bls[x] = beachLine(X);
  }
  const colN = new Float64Array(C).fill(NaN);
  const colSeg = new Float64Array(C);
  const colCrest = new Float64Array(C);
  const colTrail = new Float64Array(C);
  const crestCache = { n: NaN, seg: 0, crestPx: 0, trailBase: 0 };
  const szBuf = new Float64Array(3), scBuf = new Float64Array(3), wcBuf = new Float64Array(3);
  const tmpSea = new Float64Array(3), tmpRiv = new Float64Array(3), tmpTint = new Float64Array(3);
  let changed = 0, full = 0;
  for (let y = 0; y < C; y++) {
    const Y = cy0 + y;
    for (let x = 0; x < C; x++) {
      const qf = (y + G) * WS + (x + G);
      if (!(vBuf[qf] & 128)) continue;
      const q = (y * S) + (x + PAD) + PAD * S; // (y + PAD) * S + (x + PAD)
      const X = cx0 + x, p = (y * C + x) * 3;
      let a = waterWeight(w, q, foreign[qf], structure[qf]);
      let touched = false;
      const bl = w.beach?.[x + PAD];
      if (bl) {
        const d = Y - bl.y, e = bl.w * (1 - w.river[q]) * (w.bridge ? 1 - w.bridge[q] : 1);
        a += ((d > 0 ? smooth01(d / 14) : 0) - a) * e * smooth01((bl.fill + 400 + d) / 200);
        let s = d < 14 ? e * smooth01((gap[qf] - 0.4) / 0.2) * smooth01((own[qf] - 0.2) / 0.5) * smooth01((bl.fill + d) / 40) * (1 - smooth01(d / 14)) : 0;
        const hasZ = d < 14 && sandZoneInto(X, Y, d, szBuf);
        if (hasZ) s = Math.max(s * (1 - szBuf[1]), e * szBuf[0] * (1 - szBuf[1]) * (1 - 0.9 * dry[qf] * (1 - szBuf[2])) * (1 - smooth01((leaf[qf] - 0.35) / 0.3) * smooth01((-d - 190) / 50)) * (1 - smooth01(d / 14)));
        const fw = e * 0.7 * (hasZ ? 1 - 0.8 * szBuf[1] : 1) * (1 - smooth01((Math.abs(d) - 2) / 6));
        if (s > 0.002 || fw > 0.002) {
          sandColourInto(X, Y, -d, scBuf);
          for (let c = 0; c < 3; c++) { let v = out[p + c] + (scBuf[c] - out[p + c]) * s; v += (244 - v) * fw; out[p + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v); }
          touched = true;
        }
      }
      if (touched && a <= 0.002) changed++;
      if (a <= 0.002) continue;
      const cy = swellOriginFromLine(Y, coastY[x], bls[x]);
      crestCache.n = colN[x];
      if (!Number.isNaN(crestCache.n)) {
        crestCache.seg = colSeg[x];
        crestCache.crestPx = colCrest[x];
        crestCache.trailBase = colTrail[x];
      }
      waterColourInto(X, Y, w.river[q], cy, seaTint, riverTint, wcBuf, tmpSea, tmpRiv, tmpTint, crestCache);
      if (crestCache.n !== colN[x]) {
        colN[x] = crestCache.n;
        colSeg[x] = crestCache.seg;
        colCrest[x] = crestCache.crestPx;
        colTrail[x] = crestCache.trailBase;
      }
      for (let c = 0; c < 3; c++) { const v = out[p + c] + (wcBuf[c] - out[p + c]) * a; out[p + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v); }
      changed++;
      if (a > 0.98) full++;
    }
  }
  return { out, stats: { model: OSM_WATER_MODEL, osm_water_share: +w.coreWaterShare.toFixed(3), blended_share: +(changed / (C * C)).toFixed(3), replaced_share: +(full / (C * C)).toFixed(3) } };
}

/**
 * Composite procedural water over the core of cell (i, j). `classes` maps cell id ->
 * classifyCore() taken before any composite; cells not in it are read from the canvas
 * (their cores are not changed by this pass). Returns stats or null (no OSM water).
 */
export function compositeWater(canvas, i, j, { classes, cellIdOf, seaTint = null, riverTint = null } = {}) {
  if (!isCellWet(i, j)) return null;
  const G = WATER_MARGIN, WS = COMP_WS;
  const { rgb: Cv, filled } = canvas.read(i * C - H - G, j * C - H - G, WS, WS);
  const vBuf = buildCompositeClasses(Cv, filled, i, j, classes, cellIdOf);
  const coreRgb = extractCompositeCoreRgb(Cv);
  const res = compositeWaterFromBuffers({ i, j, vBuf, coreRgb, seaTint, riverTint });
  if (!res) return null;
  const coreFilled = new Uint8Array(C * C);
  for (let y = 0; y < C; y++) {
    const src = (y + G) * WS + G;
    for (let x = 0; x < C; x++) coreFilled[y * C + x] = filled[src + x];
  }
  canvas.write(i * C - H, j * C - H, C, C, res.out, coreFilled);
  return res.stats;
}

// ---------------- tint fields ----------------
export function tintFieldGrid(extent, S = 64) {
  const [ia, ib, ja, jb] = extent;
  const gx0 = Math.floor(((ia - 1) * C) / S), gy0 = Math.floor(((ja - 1) * C) / S);
  const GW = Math.ceil(((ib - ia + 2) * C) / S) + 1, GH = Math.ceil(((jb - ja + 2) * C) / S) + 1;
  return { S, gx0, gy0, GW, GH };
}

export function solveOffsetField(sum, cnt, { S = 64, gx0, gy0, GW, GH }, { minCount = 64, smoothPasses = 8, iters = 600 } = {}) {
  const known = new Uint8Array(GW * GH);
  let anyKnown = false;
  for (let k = 0; k < GW * GH; k++) if (cnt[k] >= minCount) { known[k] = 1; anyKnown = true; }
  if (!anyKnown) return null;
  const fields = sum.map((s) => {
    const v = Float64Array.from(s, (x, k) => (known[k] ? x / cnt[k] : 0));
    for (let it = 0; it < iters; it++) {
      for (let y = 0; y < GH; y++) {
        const row = y * GW;
        if (y > 0 && y < GH - 1) {
          if (!known[row]) {
            let a = v[row - GW] + v[row + GW], n = 2;
            if (GW > 1) { a += v[row + 1]; n++; }
            v[row] = a / n;
          }
          for (let x = 1; x < GW - 1; x++) {
            const k = row + x;
            if (known[k]) continue;
            v[k] = (v[k - 1] + v[k + 1] + v[k - GW] + v[k + GW]) * 0.25;
          }
          if (GW > 1) {
            const k = row + GW - 1;
            if (!known[k]) v[k] = (v[k - 1] + v[k - GW] + v[k + GW]) / 3;
          }
        } else {
          for (let x = 0; x < GW; x++) {
            const k = row + x;
            if (known[k]) continue;
            let a = 0, n = 0;
            if (x > 0) { a += v[k - 1]; n++; } if (x < GW - 1) { a += v[k + 1]; n++; }
            if (y > 0) { a += v[k - GW]; n++; } if (y < GH - 1) { a += v[k + GW]; n++; }
            v[k] = a / n;
          }
        }
      }
    }
    let a = v;
    for (let p = 0; p < smoothPasses; p++) {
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
 * One smooth RGB offset field (64 px bins, membrane-filled, widely smoothed) fitted to
 * samples (X, Y, [dr, dg, db]) given by `each(add)`. Returns tint(X, Y) or null.
 */
export function fitOffsetField(extent, each, { S = 64, minCount = 64, smoothPasses = 8, iters = 600 } = {}) {
  const grid = tintFieldGrid(extent, S);
  const { gx0, gy0, GW, GH } = grid;
  const sum = [0, 1, 2].map(() => new Float64Array(GW * GH)), cnt = new Float64Array(GW * GH);
  each((X, Y, d) => {
    const gx = Math.floor(X / S) - gx0, gy = Math.floor(Y / S) - gy0;
    if (gx < 0 || gy < 0 || gx >= GW || gy >= GH) return;
    const k = gy * GW + gx;
    sum[0][k] += d[0]; sum[1][k] += d[1]; sum[2][k] += d[2]; cnt[k]++;
  });
  return solveOffsetField(sum, cnt, grid, { minCount, smoothPasses, iters });
}

/**
 * tint(X, Y) of a fitted field state { S, gx0, gy0, GW, GH, fields: [3 x Float64Array] }
 * (bilinear between bin centres). The state is kept on the function (.state), so a field
 * can be stored and compared (incremental stitch, #125).
 */
export function offsetSampler(state) {
  const { S, gx0, gy0, GW, GH, fields } = state;
  const f0 = fields[0], f1 = fields[1], f2 = fields[2];
  const tint = (X, Y) => {
    const u = clamp(X / S - gx0 - 0.5, 0, GW - 1.001), v = clamp(Y / S - gy0 - 0.5, 0, GH - 1.001);
    const x0 = Math.floor(u), y0 = Math.floor(v), fx = u - x0, fy = v - y0, k = y0 * GW + x0;
    const x1 = Math.min(GW - 1, x0 + 1) - x0, y1 = (Math.min(GH - 1, y0 + 1) - y0) * GW;
    const mfx = 1 - fx, mfy = 1 - fy;
    return [
      (f0[k] * mfx + f0[k + x1] * fx) * mfy + (f0[k + y1] * mfx + f0[k + y1 + x1] * fx) * fy,
      (f1[k] * mfx + f1[k + x1] * fx) * mfy + (f1[k + y1] * mfx + f1[k + y1 + x1] * fx) * fy,
      (f2[k] * mfx + f2[k + x1] * fx) * mfy + (f2[k + y1] * mfx + f2[k + y1 + x1] * fx) * fy,
    ];
  };
  tint.into = (X, Y, out) => {
    const u = clamp(X / S - gx0 - 0.5, 0, GW - 1.001), v = clamp(Y / S - gy0 - 0.5, 0, GH - 1.001);
    const x0 = Math.floor(u), y0 = Math.floor(v), fx = u - x0, fy = v - y0, k = y0 * GW + x0;
    const x1 = Math.min(GW - 1, x0 + 1) - x0, y1 = (Math.min(GH - 1, y0 + 1) - y0) * GW;
    const mfx = 1 - fx, mfy = 1 - fy;
    out[0] = (f0[k] * mfx + f0[k + x1] * fx) * mfy + (f0[k + y1] * mfx + f0[k + y1 + x1] * fx) * fy;
    out[1] = (f1[k] * mfx + f1[k + x1] * fx) * mfy + (f1[k + y1] * mfx + f1[k + y1 + x1] * fx) * fy;
    out[2] = (f2[k] * mfx + f2[k + x1] * fx) * mfy + (f2[k + y1] * mfx + f2[k + y1 + x1] * fx) * fy;
  };
  tint.state = state;
  return tint;
}

export function extentOf(cells) {
  let i0 = Infinity, i1 = -Infinity, j0 = Infinity, j1 = -Infinity;
  for (let k = 0; k < cells.length; k++) {
    const ci = cells[k].i, cj = cells[k].j;
    if (ci < i0) i0 = ci; if (ci > i1) i1 = ci;
    if (cj < j0) j0 = cj; if (cj > j1) j1 = cj;
  }
  return [i0, i1, j0, j1];
}

/** Collect exact bin-indexed sea and river tint deltas for one cell (lightweight: skips chamfer/seaCell/bridgeMask). */
export function collectCellWaterTintSamples(i, j, rgb, filled, { S, gx0, gy0, GW, GH }) {
  if (!isCellWet(i, j)) return null;
  const WS = C + 2 * PAD, X0 = i * C - H - PAD, Y0 = j * C - H - PAD;
  const cx0 = i * C - H, cy0 = j * C - H;
  const riv = riverBinary(X0, Y0, WS);
  let anyRiv = false;
  for (let q = 0; q < WS * WS; q++) if (riv[q]) { anyRiv = true; break; }
  let seaCore = null, water = null, rv = null;
  if (!anyRiv) {
    seaCore = seaBinary(cx0, cy0, C, C);
  } else {
    const sea = seaBinary(X0, Y0, WS, WS);
    water = new Uint8Array(WS * WS);
    for (let q = 0; q < WS * WS; q++) {
      if (sea[q]) riv[q] = 0;
      water[q] = sea[q] | riv[q];
    }
    rv = Float32Array.from(riv);
    rv = boxBlur(boxBlur(rv, WS, WS, RIVER_FADE), WS, WS, RIVER_FADE);
    for (let q = 0; q < WS * WS; q++) rv[q] = riv[q] ? 1 : Math.min(1, 2 * rv[q]);
  }
  const bls = new Array(C);
  const cyArr = new Float64Array(C);
  for (let x = 0; x < C; x += 2) {
    const X = cx0 + x;
    bls[x] = beachLine(X);
    cyArr[x] = coastPy(X);
  }
  const colN = new Float64Array(C).fill(NaN);
  const colSeg = new Float64Array(C);
  const colCrest = new Float64Array(C);
  const colTrail = new Float64Array(C);
  const crestCache = { n: NaN, seg: 0, crestPx: 0, trailBase: 0 };
  const tmp = new Float64Array(3);
  const seaK = [], seaD = [], rivK = [], rivD = [];
  for (let y = 0; y < C; y += 2) {
    const Y = cy0 + y;
    const gy = Math.floor(Y / S) - gy0;
    if (gy < 0 || gy >= GH) continue;
    const gRow = gy * GW;
    for (let x = 0; x < C; x += 2) {
      const p = y * C + x;
      if (!filled[p]) continue;
      if (!anyRiv) {
        if (!seaCore[p]) continue;
      } else {
        const q = (y + PAD) * WS + (x + PAD);
        if (!water[q]) continue;
      }
      const r = rgb[p * 3], g = rgb[p * 3 + 1], b = rgb[p * 3 + 2];
      if (!isWater(r, g, b) || isDark(r, g, b)) continue;
      const X = cx0 + x;
      const gx = Math.floor(X / S) - gx0;
      if (gx < 0 || gx >= GW) continue;
      const k = gRow + gx;
      if (!anyRiv) {
        crestCache.n = colN[x];
        if (!Number.isNaN(crestCache.n)) {
          crestCache.seg = colSeg[x]; crestCache.crestPx = colCrest[x]; crestCache.trailBase = colTrail[x];
        }
        const foam = seaPixelInto(X, Y, swellOriginFromLine(Y, cyArr[x], bls[x]), tmp, crestCache);
        if (crestCache.n !== colN[x]) {
          colN[x] = crestCache.n; colSeg[x] = crestCache.seg; colCrest[x] = crestCache.crestPx; colTrail[x] = crestCache.trailBase;
        }
        if (foam <= 0.15) {
          seaK.push(k);
          seaD.push(r - tmp[0], g - tmp[1], b - tmp[2]);
        }
      } else {
        const q = (y + PAD) * WS + (x + PAD);
        const rWeight = rv[q];
        if (rWeight >= 0.98 && riv[q]) {
          riverPixelInto(X, Y, tmp);
          rivK.push(k);
          rivD.push(r - tmp[0], g - tmp[1], b - tmp[2]);
        }
        if (rWeight <= 0.05) {
          crestCache.n = colN[x];
          if (!Number.isNaN(crestCache.n)) {
            crestCache.seg = colSeg[x]; crestCache.crestPx = colCrest[x]; crestCache.trailBase = colTrail[x];
          }
          const foam = seaPixelInto(X, Y, swellOriginFromLine(Y, cyArr[x], bls[x]), tmp, crestCache);
          if (crestCache.n !== colN[x]) {
            colN[x] = crestCache.n; colSeg[x] = crestCache.seg; colCrest[x] = crestCache.crestPx; colTrail[x] = crestCache.trailBase;
          }
          if (foam <= 0.15) {
            seaK.push(k);
            seaD.push(r - tmp[0], g - tmp[1], b - tmp[2]);
          }
        }
      }
    }
  }
  return {
    seaK: Int32Array.from(seaK),
    seaD: Float64Array.from(seaD),
    rivK: Int32Array.from(rivK),
    rivD: Float64Array.from(rivD),
  };
}

/**
 * Tint fields for the composite, fitted to the model's own water in the cores of `cells`
 * (OSM sea, away from rivers, for the sea; inside OSM river polygons for the river), so
 * the procedural water continues the colour of the water the model drew next to it.
 */
export function fitWaterTints(canvas, cells, extentCells = cells) {
  if (!cells.length) return { seaTint: null, riverTint: null };
  const ext = extentOf(extentCells);
  const grid = tintFieldGrid(ext, 64);
  const nBins = grid.GW * grid.GH;
  const seaSum = [0, 1, 2].map(() => new Float64Array(nBins)), seaCnt = new Float64Array(nBins);
  const rivSum = [0, 1, 2].map(() => new Float64Array(nBins)), rivCnt = new Float64Array(nBins);
  for (const c of cells) {
    if (!isCellWet(c.i, c.j)) continue;
    const { rgb, filled } = canvas.read(c.i * C - H, c.j * C - H, C, C);
    const s = collectCellWaterTintSamples(c.i, c.j, rgb, filled, grid);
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
  return {
    seaTint: solveOffsetField(seaSum, seaCnt, grid),
    riverTint: solveOffsetField(rivSum, rivCnt, grid, { minCount: 24 }),
  };
}
