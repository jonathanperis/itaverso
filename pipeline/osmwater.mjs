// OSM water in the grid projection (#138): the ground truth the audit (audit.mjs) checks
// the stylized cores against, and the mask the stitcher (stitch.mjs) composites
// procedural water over. Free and deterministic: OSM data only, no Google, no xAI.
//
//  - sea: seaward of OSM natural=coastline (tools/grid/cache/overpass1.json). A pixel is
//    sea when a ray straight down the screen (toward the open sea) crosses the coastline
//    an even number of times; the mainland coast and the closed island rings both count,
//    so islands are land. The river and estuary inside the coastline are not sea.
//  - river: OSM river, estuary and canal polygons (river.json, from overpass3.json),
//    and, for the audit, the river/stream/canal centrelines drawn with their half-width.
//
// Data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { lonlatToPx } from "./grid.mjs";
import { RIVER, prepareWater, waterBinary } from "./river.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
export const OSM_ATTRIBUTION = "© OpenStreetMap contributors, ODbL 1.0";

/** Coastline segments in canvas px: [ax, ay, bx, by] with their x range, from the OSM cache. */
function loadCoast() {
  const f = path.join(here, "..", "tools", "grid", "cache", "overpass1.json");
  const segs = [];
  for (const e of JSON.parse(fs.readFileSync(f, "utf8")).elements) {
    if (e.type !== "way" || e.tags?.natural !== "coastline" || !e.geometry) continue;
    const pts = e.geometry.map((g) => lonlatToPx(g.lon, g.lat, 0));
    for (let k = 0; k + 1 < pts.length; k++) segs.push([pts[k][0], pts[k][1], pts[k + 1][0], pts[k + 1][1]]);
  }
  return segs;
}
let COAST = null;
const coast = () => (COAST ??= loadCoast());

const COAST_BUCKET_PX = 256;
const coastIndexCache = new WeakMap();
function getCoastBuckets(segs) {
  let idx = coastIndexCache.get(segs);
  if (idx) return idx;
  const buckets = new Map();
  for (let i = 0; i < segs.length; i++) {
    const seg = segs[i], ax = seg[0], bx = seg[2];
    if (ax === bx) continue;
    const xLo = ax < bx ? ax : bx, xHi = ax < bx ? bx : ax;
    const b0 = Math.floor(xLo / COAST_BUCKET_PX), b1 = Math.floor(xHi / COAST_BUCKET_PX);
    for (let b = b0; b <= b1; b++) {
      let arr = buckets.get(b);
      if (!arr) { arr = []; buckets.set(b, arr); }
      arr.push(seg);
    }
  }
  idx = buckets;
  coastIndexCache.set(segs, idx);
  return idx;
}

/** Binary sea mask (Uint8, w x h) of the canvas region at (X0, Y0). */
export function seaBinary(X0, Y0, w, h, segs = coast()) {
  const m = new Uint8Array(w * h);
  const buckets = getCoastBuckets(segs);
  const ys = [];
  let lastBk = NaN, near = null;
  for (let x = 0; x < w; x++) {
    const X = X0 + x + 0.5;
    const bk = Math.floor(X / COAST_BUCKET_PX);
    if (bk !== lastBk) {
      lastBk = bk;
      near = buckets.get(bk) || null;
    }
    if (!near) {
      for (let y = 0; y < h; y++) m[y * w + x] = 1;
      continue;
    }
    ys.length = 0;
    for (let i = 0; i < near.length; i++) {
      const seg = near[i], ax = seg[0], bx = seg[2];
      if ((ax > X) !== (bx > X)) ys.push(seg[1] + ((X - ax) * (seg[3] - seg[1])) / (bx - ax));
    }
    if (!ys.length) {
      for (let y = 0; y < h; y++) m[y * w + x] = 1;
      continue;
    }
    if (ys.length > 1) ys.sort((a, b) => a - b);
    // walk the column from the bottom: below the last crossing is sea
    let k = ys.length, sea = true;
    for (let y = h - 1; y >= 0; y--) {
      const Y = Y0 + y + 0.5;
      while (k > 0 && ys[k - 1] > Y) { k--; sea = !sea; }
      if (sea) m[y * w + x] = 1;
    }
  }
  return m;
}

const RINGS_ONLY = prepareWater(RIVER.rings_px, []);
const RINGS_AND_LINES = prepareWater(RIVER.rings_px, RIVER.lines_px || []);
/** Binary river/estuary mask (Uint8, S x S); `lines` adds the buffered centrelines (streams). */
export function riverBinary(X0, Y0, S, { lines = false } = {}) {
  return waterBinary(X0, Y0, S, lines ? RINGS_AND_LINES : RINGS_ONLY);
}

/**
 * Chamfer distance (px, capped at `cap`) from each pixel with mask[p] = 1 to the nearest
 * pixel with mask = 0. Exact for any pixel whose nearest 0 lies inside the region, so a
 * region padded by `cap` gives the same values as the whole canvas (seam-consistent).
 */
export function chamfer(mask, w, h, cap) {
  const d = new Float32Array(w * h);
  for (let p = 0; p < w * h; p++) d[p] = mask[p] ? cap : 0;
  const s2 = Math.SQRT2;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const p = y * w + x; let v = d[p]; if (!v) continue;
    if (x > 0) v = Math.min(v, d[p - 1] + 1);
    if (y > 0) { v = Math.min(v, d[p - w] + 1); if (x > 0) v = Math.min(v, d[p - w - 1] + s2); if (x < w - 1) v = Math.min(v, d[p - w + 1] + s2); }
    d[p] = v;
  }
  for (let y = h - 1; y >= 0; y--) for (let x = w - 1; x >= 0; x--) {
    const p = y * w + x; let v = d[p]; if (!v) continue;
    if (x < w - 1) v = Math.min(v, d[p + 1] + 1);
    if (y < h - 1) { v = Math.min(v, d[p + w] + 1); if (x < w - 1) v = Math.min(v, d[p + w + 1] + s2); if (x > 0) v = Math.min(v, d[p + w - 1] + s2); }
    d[p] = v;
  }
  return d;
}

let _blurTmp = new Float32Array(0);
let _blurCol = new Float64Array(0);

/** Separable box blur (radius r) of a w x h float image; pixels outside count as `edge`. */
export function boxBlur(src, w, h, r, edge = 0) {
  const nPx = w * h;
  if (_blurTmp.length < nPx) _blurTmp = new Float32Array(nPx);
  if (_blurCol.length < w) _blurCol = new Float64Array(w);
  const tmp = _blurTmp, colSum = _blurCol;
  const out = new Float32Array(nPx);
  const invN = 1 / (2 * r + 1);
  const xInit = Math.min(r, w);
  const xLeftEnd = Math.min(w, r);
  const xMidEnd = Math.max(xLeftEnd, w - r);

  // Horizontal pass
  for (let y = 0; y < h; y++) {
    const ro = y * w;
    let s = edge * (r + (r > w ? r - w : 0));
    for (let x = 0; x < xInit; x++) s += src[ro + x];
    for (let x = 0; x < xLeftEnd; x++) {
      s += x + r < w ? src[ro + x + r] : edge;
      tmp[ro + x] = s * invN;
      s -= edge;
    }
    for (let x = xLeftEnd; x < xMidEnd; x++) {
      s += src[ro + x + r];
      tmp[ro + x] = s * invN;
      s -= src[ro + x - r];
    }
    for (let x = xMidEnd; x < w; x++) {
      s += edge;
      tmp[ro + x] = s * invN;
      s -= x - r >= 0 ? src[ro + x - r] : edge;
    }
  }

  // Vertical pass: row-major (y outer, x inner) with L1-resident colSum sliding accumulator
  const yInit = Math.min(r, h);
  const initEdge = edge * (r + (r > h ? r - h : 0));
  for (let x = 0; x < w; x++) colSum[x] = initEdge;
  for (let y = 0; y < yInit; y++) {
    const ro = y * w;
    for (let x = 0; x < w; x++) colSum[x] += tmp[ro + x];
  }
  const yTopEnd = Math.min(h, r);
  const yMidEnd = Math.max(yTopEnd, h - r);
  for (let y = 0; y < yTopEnd; y++) {
    const outOff = y * w;
    if (y + r < h) {
      const addOff = (y + r) * w;
      for (let x = 0; x < w; x++) {
        const v = colSum[x] + tmp[addOff + x];
        out[outOff + x] = v * invN;
        colSum[x] = v - edge;
      }
    } else {
      for (let x = 0; x < w; x++) {
        const v = colSum[x] + edge;
        out[outOff + x] = v * invN;
        colSum[x] = v - edge;
      }
    }
  }
  for (let y = yTopEnd; y < yMidEnd; y++) {
    const addOff = (y + r) * w, subOff = (y - r) * w, outOff = y * w;
    for (let x = 0; x < w; x++) {
      const v = colSum[x] + tmp[addOff + x];
      out[outOff + x] = v * invN;
      colSum[x] = v - tmp[subOff + x];
    }
  }
  for (let y = yMidEnd; y < h; y++) {
    const outOff = y * w;
    if (y - r >= 0) {
      const subOff = (y - r) * w;
      for (let x = 0; x < w; x++) {
        const v = colSum[x] + edge;
        out[outOff + x] = v * invN;
        colSum[x] = v - tmp[subOff + x];
      }
    } else {
      for (let x = 0; x < w; x++) {
        const v = colSum[x] + edge;
        out[outOff + x] = v * invN;
        colSum[x] = v - edge;
      }
    }
  }
  return out;
}

/** Does any OSM sea or river polygon reach into the square region? (cheap pre-check) */
export function anyWater(X0, Y0, S) {
  const sea = seaBinary(X0, Y0, S, S);
  for (let q = 0; q < sea.length; q += 7) if (sea[q]) return true;
  const riv = riverBinary(X0, Y0, S);
  for (let q = 0; q < riv.length; q += 7) if (riv[q]) return true;
  return false;
}

// ---------------- conditioning image for the image model ----------------
export const MASK_COLOURS = { land: [236, 226, 200], sea: [30, 120, 200], river: [22, 104, 88] };
/**
 * Raw RGB (S x S) OSM land/water map of the canvas square at (X0, Y0): beige land, blue
 * sea, dark teal river and estuary (polygons and buffered centrelines). Sent to the image
 * model as an extra input by prompts with "osm_mask": true (generate.mjs). OSM data only.
 */
export function osmMaskRegion(X0, Y0, S) {
  const sea = seaBinary(X0, Y0, S, S), riv = riverBinary(X0, Y0, S, { lines: true });
  const out = Buffer.alloc(S * S * 3);
  for (let q = 0; q < S * S; q++) out.set(sea[q] ? MASK_COLOURS.sea : riv[q] ? MASK_COLOURS.river : MASK_COLOURS.land, q * 3);
  return out;
}
