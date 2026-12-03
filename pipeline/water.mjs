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
import { CELL_PX } from "./grid.mjs";
import { seaBinary, riverBinary, chamfer, boxBlur } from "./osmwater.mjs";
import { beachLine, sandColour, sandZone, swellOrigin } from "./beach.mjs";
import { waterColour, coastPy, riverPixel, seaPixel } from "./sea.mjs";

export const OSM_WATER_MODEL = "osm-water-v6";
export const SEA_FAR_M = 128, SEA_FAR_F = 96; // px from OSM land: procedural water from 128 px, fully from 224 px
export const RIVER_FAR_M = 20, RIVER_FAR_F = 24;
export const SEA_CELL_SHARE = 0.75, SEA_CELL_F = 48;
export const BRIDGE_PAD = 24, BRIDGE_F = 6;
const BRIDGES = JSON.parse(fs.readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "bridges.json"), "utf8")).lines_px;
/** Soft mask (0..1, S x S) of OSM bridge decks around canvas (X0, Y0). */
export function bridgeMask(X0, Y0, S) {
  const m = new Float32Array(S * S);
  let any = false;
  for (const ln of BRIDGES) {
    const r = ln.half_width_px + BRIDGE_PAD;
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
        if (ex * ex + ey * ey <= r * r) { m[y * S + x] = 1; any = true; }
      }
    }
  }
  return any ? boxBlur(m, S, S, BRIDGE_F) : null;
}
const NEAR_RAMP = 16, FOREIGN_GROW = 8, FOREIGN_SOFT = 4, RIVER_FADE = 40;
const PAD = 256; // >= SEA_FAR_M + SEA_FAR_F and every blur radius: values inside the core do not depend on the window
const C = CELL_PX, H = C / 2;

const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
const smooth01 = (t) => { const x = clamp(t, 0, 1); return x * x * (3 - 2 * x); };
const luma = (r, g, b) => 0.299 * r + 0.587 * g + 0.114 * b;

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
/** Share of the core of cell (i, j) that is OSM sea (sampled every 8 px). */
export function cellSeaShare(i, j) {
  const m = seaBinary(i * C - H, j * C - H, C, C);
  let n = 0;
  for (let y = 0; y < C; y += 8) for (let x = 0; x < C; x += 8) n += m[y * C + x];
  return (n * 64) / (C * C);
}

/**
 * OSM water around the core of cell (i, j), on the core plus PAD px: sea, river (polygons,
 * not the sea), distance into the water from OSM land, riverness (0 sea .. 1 river).
 */
export function cellWater(i, j) {
  const S = C + 2 * PAD, X0 = i * C - H - PAD, Y0 = j * C - H - PAD;
  const sea = seaBinary(X0, Y0, S, S), riv = riverBinary(X0, Y0, S);
  const water = new Uint8Array(S * S);
  let coreWater = 0;
  for (let q = 0; q < S * S; q++) {
    if (sea[q]) riv[q] = 0;
    water[q] = sea[q] | riv[q];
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
  const dist = chamfer(water, S, S, PAD);
  let rv = Float32Array.from(riv);
  rv = boxBlur(boxBlur(rv, S, S, RIVER_FADE), S, S, RIVER_FADE);
  for (let q = 0; q < S * S; q++) rv[q] = riv[q] ? 1 : Math.min(1, 2 * rv[q]);
  // sea-cell factor: 1 inside cells whose core is >= SEA_CELL_SHARE OSM sea (a function of the
  // cell only, so of canvas coordinates), feathered across cell edges
  const share = new Map();
  const seaShare = (ci, cj) => {
    const k = `${ci},${cj}`;
    if (!share.has(k)) {
      const m = seaBinary(ci * C - H, cj * C - H, C, C);
      let n = 0;
      for (let y = 0; y < C; y += 8) for (let x = 0; x < C; x += 8) n += m[y * C + x];
      share.set(k, (n * 64) / (C * C));
    }
    return share.get(k);
  };
  let seaCell = new Float32Array(S * S);
  for (let y = 0; y < S; y++) {
    const cj = Math.floor((Y0 + y + H) / C);
    for (let x = 0; x < S; x++) {
      const ci = Math.floor((X0 + x + H) / C);
      seaCell[y * S + x] = seaShare(ci, cj) >= SEA_CELL_SHARE ? 1 : 0;
    }
  }
  // full strength inside a sea cell (a feather centred on the cell edge left the top strip of
  // a sea cell half-replaced: faint ghost houses at the waterline, owner's #178 spot 4), fading
  // only into the neighbouring cell over SEA_CELL_F px
  const edge = boxBlur(seaCell, S, S, SEA_CELL_F, 0);
  // inside a sea cell the factor is 1 by its own flag (corners included, where a blur of the
  // region is only ~0.25); outside it fades with the blur
  for (let q = 0; q < S * S; q++) seaCell[q] = seaCell[q] ? 1 : Math.min(1, 2 * edge[q]);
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
const LINE_R = 6, LINE_DROP = 38;
export function classifyCore(canvas, i, j) {
  const M = LINE_R, WS = C + 2 * M;
  const { rgb, filled } = canvas.read(i * C - H - M, j * C - H - M, WS, WS);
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

/** Radius (px) of the neighbourhood that decides whether an object stands on sand. */
const SAND_R = 40;
/** Radius (px) over which an object's own size is judged: 10 m across. */
const OBJECT_R = 20;
/** Canvas px around a core that its water composite reads. */
export const WATER_MARGIN = FOREIGN_GROW + FOREIGN_SOFT + SAND_R + 2;

/**
 * Composite procedural water over the core of cell (i, j). `classes` maps cell id ->
 * classifyCore() taken before any composite; cells not in it are read from the canvas
 * (their cores are not changed by this pass). Returns stats or null (no OSM water).
 */
export function compositeWater(canvas, i, j, { classes, cellIdOf, seaTint = null, riverTint = null } = {}) {
  const w = cellWater(i, j);
  if (!w) return null;
  const { S, X0, Y0 } = w;
  // foreign / structure over the window (core + FOREIGN_GROW + FOREIGN_SOFT margin is enough)
  const G = WATER_MARGIN, L = PAD - G, WS = C + 2 * G;
  const fRaw = new Float32Array(WS * WS), sRaw = new Float32Array(WS * WS);
  const leafRaw = new Float32Array(WS * WS), shallow = new Float32Array(WS * WS), sand = new Float32Array(WS * WS), open = new Float32Array(WS * WS);
  const { rgb: Cv, filled } = canvas.read(X0 + L, Y0 + L, WS, WS);
  for (let y = 0; y < WS; y++) for (let x = 0; x < WS; x++) {
    const X = X0 + L + x, Y = Y0 + L + y, q = y * WS + x;
    const ci = Math.floor((X + H) / C), cj = Math.floor((Y + H) / C);
    const cls = classes.get(cellIdOf(ci, cj));
    let v;
    if (cls) v = cls[(Y - (cj * C - H)) * C + (X - (ci * C - H))];
    else if (filled[q]) { const r = Cv[q * 3], g = Cv[q * 3 + 1], b = Cv[q * 3 + 2]; v = (isForeign(r, g, b) ? 1 : 0) | (isStructure(r, g, b) ? 2 : 0) | (isBeach(r, g, b) ? 4 : 0) | (isShallows(r, g, b) ? 8 : 0) | (isLeaf(r, g, b) ? 16 : 0); }
    else v = 0;
    fRaw[q] = v & 1; sRaw[q] = (v >> 1) & 1; shallow[q] = v & 8 ? 1 : 0; leafRaw[q] = v & 16 ? 1 : 0;
    if (filled[q] && !(v & 1)) { open[q] = 1; if (v & 4) sand[q] = 1; }
  }
  // grow foreign objects by FOREIGN_GROW px (any foreign pixel nearby), then soften
  const grown = boxBlur(fRaw, WS, WS, FOREIGN_GROW);
  for (let q = 0; q < WS * WS; q++) grown[q] = grown[q] > 0.12 ? 1 : 0;
  const foreign = boxBlur(grown, WS, WS, FOREIGN_SOFT), structure = boxBlur(sRaw, WS, WS, 1);
  // umbrellas, people and huts on a drawn beach (seaward of the OSM shoreline) stay: painting sea over
  // them, while the sand around them is kept, left teal spots on the sand (#149, x-6_y2)
  // only small objects: a house or rock fills most of its own neighbourhood and is still replaced
  const sandNear = boxBlur(sand, WS, WS, SAND_R), openNear = boxBlur(open, WS, WS, SAND_R), crowd = boxBlur(fRaw, WS, WS, OBJECT_R);
  for (let q = 0; q < WS * WS; q++) foreign[q] *= 1 - smooth01((sandNear[q] / (openNear[q] + 0.05) - 0.55) / 0.3) * (1 - smooth01((crowd[q] - 0.35) / 0.15));
  // drawn sea to fill with sand: where most of the 12 m around is sea, so streams and drains stay
  const gap = w.beach ? boxBlur(shallow, WS, WS, 24) : null, own = w.beach ? boxBlur(shallow, WS, WS, 2) : null;
  // dense saturated green over 10 m: dune plants and the road bank, never sand (ghost trees are pale);
  // only from about 50 m up the beach: near the water, sand fading into sea passes through the same greens
  const leaf = w.beach ? boxBlur(leafRaw, WS, WS, 20) : null;
  const dry = w.beach ? boxBlur(sand, WS, WS, 3) : null;
  // the core
  const { rgb: core, filled: coreFilled } = canvas.read(i * C - H, j * C - H, C, C);
  const out = Uint8Array.from(core);
  const coastY = new Float64Array(C);
  for (let x = 0; x < C; x++) coastY[x] = coastPy(i * C - H + x);
  let changed = 0, full = 0;
  for (let y = 0; y < C; y++) for (let x = 0; x < C; x++) {
    const q = (y + PAD) * S + (x + PAD), qf = (y + G) * WS + (x + G);
    if (!coreFilled[y * C + x]) continue;
    const X = i * C - H + x, Y = j * C - H + y, p = (y * C + x) * 3;
    let a = waterWeight(w, q, foreign[qf], structure[qf]);
    let touched = false;
    const bl = w.beach?.[x + PAD];
    if (bl) {
      const d = Y - bl.y, e = bl.w * (1 - w.river[q]) * (w.bridge ? 1 - w.bridge[q] : 1);
      a += ((d > 0 ? smooth01(d / 14) : 0) - a) * e * smooth01((bl.fill + 400 + d) / 200);
      let s = d < 14 ? e * smooth01((gap[qf] - 0.4) / 0.2) * smooth01((own[qf] - 0.2) / 0.5) * smooth01((bl.fill + d) / 40) * (1 - smooth01(d / 14)) : 0;
      const z = d < 14 ? sandZone(X, Y, d) : null;
      if (z) s = Math.max(s * (1 - z.stream), e * z.w * (1 - z.stream) * (1 - 0.9 * dry[qf] * (1 - z.full)) * (1 - smooth01((leaf[qf] - 0.35) / 0.3) * smooth01((-d - 190) / 50)) * (1 - smooth01(d / 14)));
      // the swash: a thin foam edge along the line
      const fw = e * 0.7 * (z ? 1 - 0.8 * z.stream : 1) * (1 - smooth01((Math.abs(d) - 2) / 6));
      if (s > 0.002 || fw > 0.002) {
        const sc = sandColour(X, Y, -d);
        for (let c = 0; c < 3; c++) { let v = out[p + c] + (sc[c] - out[p + c]) * s; v += (244 - v) * fw; out[p + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v); }
        touched = true;
      }
    }
    if (touched && a <= 0.002) changed++;
    if (a <= 0.002) continue;
    const cy = swellOrigin(X, Y, coastY[x]);
    const col = waterColour(X, Y, { river: w.river[q], coastY: cy, seaTint, riverTint });
    for (let c = 0; c < 3; c++) { const v = out[p + c] + (col[c] - out[p + c]) * a; out[p + c] = v < 0 ? 0 : v > 255 ? 255 : Math.round(v); }
    changed++;
    if (a > 0.98) full++;
  }
  canvas.write(i * C - H, j * C - H, C, C, out, coreFilled);
  return { model: OSM_WATER_MODEL, osm_water_share: +w.coreWaterShare.toFixed(3), blended_share: +(changed / (C * C)).toFixed(3), replaced_share: +(full / (C * C)).toFixed(3) };
}

// ---------------- tint fields ----------------
/**
 * One smooth RGB offset field (64 px bins, membrane-filled, widely smoothed) fitted to
 * samples (X, Y, [dr, dg, db]) given by `each(add)`. Returns tint(X, Y) or null.
 */
export function fitOffsetField(extent, each, { S = 64, minCount = 64, smoothPasses = 8, iters = 600 } = {}) {
  const [ia, ib, ja, jb] = extent;
  const gx0 = Math.floor(((ia - 1) * C) / S), gy0 = Math.floor(((ja - 1) * C) / S);
  const GW = Math.ceil(((ib - ia + 2) * C) / S) + 1, GH = Math.ceil(((jb - ja + 2) * C) / S) + 1;
  const sum = [0, 1, 2].map(() => new Float64Array(GW * GH)), cnt = new Float64Array(GW * GH);
  each((X, Y, d) => {
    const gx = Math.floor(X / S) - gx0, gy = Math.floor(Y / S) - gy0;
    if (gx < 0 || gy < 0 || gx >= GW || gy >= GH) return;
    const k = gy * GW + gx;
    sum[0][k] += d[0]; sum[1][k] += d[1]; sum[2][k] += d[2]; cnt[k]++;
  });
  const known = Array.from(cnt, (n) => n >= minCount);
  if (!known.some(Boolean)) return null;
  const fields = sum.map((s) => {
    const v = Float64Array.from(s, (x, k) => (known[k] ? x / cnt[k] : 0));
    for (let it = 0; it < iters; it++) for (let y = 0; y < GH; y++) for (let x = 0; x < GW; x++) {
      const k = y * GW + x; if (known[k]) continue;
      let a = 0, n = 0;
      if (x > 0) { a += v[k - 1]; n++; } if (x < GW - 1) { a += v[k + 1]; n++; }
      if (y > 0) { a += v[k - GW]; n++; } if (y < GH - 1) { a += v[k + GW]; n++; }
      v[k] = a / n;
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
 * tint(X, Y) of a fitted field state { S, gx0, gy0, GW, GH, fields: [3 x Float64Array] }
 * (bilinear between bin centres). The state is kept on the function (.state), so a field
 * can be stored and compared (incremental stitch, #125).
 */
export function offsetSampler(state) {
  const { S, gx0, gy0, GW, GH, fields } = state;
  const tint = (X, Y) => {
    const u = clamp(X / S - gx0 - 0.5, 0, GW - 1.001), v = clamp(Y / S - gy0 - 0.5, 0, GH - 1.001);
    const x0 = Math.floor(u), y0 = Math.floor(v), fx = u - x0, fy = v - y0, k = y0 * GW + x0;
    const x1 = Math.min(GW - 1, x0 + 1) - x0, y1 = (Math.min(GH - 1, y0 + 1) - y0) * GW;
    return fields.map((f) => (f[k] * (1 - fx) + f[k + x1] * fx) * (1 - fy) + (f[k + y1] * (1 - fx) + f[k + y1 + x1] * fx) * fy);
  };
  tint.state = state;
  return tint;
}

const extentOf = (cells) => [Math.min(...cells.map((c) => c.i)), Math.max(...cells.map((c) => c.i)), Math.min(...cells.map((c) => c.j)), Math.max(...cells.map((c) => c.j))];

/**
 * Tint fields for the composite, fitted to the model's own water in the cores of `cells`
 * (OSM sea, away from rivers, for the sea; inside OSM river polygons for the river), so
 * the procedural water continues the colour of the water the model drew next to it.
 */
export function fitWaterTints(canvas, cells, extentCells = cells) {
  if (!cells.length) return { seaTint: null, riverTint: null };
  const wins = cells.map((c) => ({ c, w: cellWater(c.i, c.j) })).filter((e) => e.w);
  const ext = extentOf(extentCells);
  const sample = (riverSide) => (add) => {
    for (const { c, w } of wins) {
      const { rgb, filled } = canvas.read(c.i * C - H, c.j * C - H, C, C);
      for (let y = 0; y < C; y += 2) for (let x = 0; x < C; x += 2) {
        const q = (y + PAD) * w.S + (x + PAD), p = y * C + x;
        if (!filled[p] || !w.water[q]) continue;
        const r = rgb[p * 3], g = rgb[p * 3 + 1], b = rgb[p * 3 + 2];
        if (!isWater(r, g, b) || isDark(r, g, b)) continue;
        const X = c.i * C - H + x, Y = c.j * C - H + y;
        if (riverSide) {
          if (w.river[q] < 0.98 || !w.riv[q]) continue;
          const t = riverPixel(X, Y);
          add(X, Y, [r - t[0], g - t[1], b - t[2]]);
        } else {
          if (w.river[q] > 0.05) continue;
          const t = seaPixel(X, Y, swellOrigin(X, Y));
          if (t.foam > 0.15) continue;
          add(X, Y, [r - t[0], g - t[1], b - t[2]]);
        }
      }
    }
  };
  return { seaTint: fitOffsetField(ext, sample(false)), riverTint: fitOffsetField(ext, sample(true), { minCount: 24 }) };
}
