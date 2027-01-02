// Per-cell metrics of the photo audit (#149): our stylized core against the photo it was
// drawn from (the transient Google 3D render of the same cell, same grid camera), against
// Google 2D satellite reprojected to our image plane, and against OSM roads. Pure functions
// on pixel arrays: they return numbers only, and nothing here writes or keeps pixels.
//
// Everything runs on an analysis image of the 896 px core downscaled 4x (224 px, 1 m/px
// across the screen) and on 8 x 8 px blocks of it (8 m). Configuration and thresholds:
// photo-audit.config.json.
import { isWater, isSurf, isSand, isBlack } from "./water.mjs";

const luma = (r, g, b) => 0.299 * r + 0.587 * g + 0.114 * b;
const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
const r3 = (v) => (v === null || v === undefined || !Number.isFinite(v) ? null : +v.toFixed(3));
const r4 = (v) => (v === null || v === undefined || !Number.isFinite(v) ? null : +v.toFixed(4));

// colour classes
export const CLS = { other: 0, water: 1, veg: 2, sand: 3, built: 4, dark: 5 };
export const NCLS = 6;

/** Raw RGB (W x W x 3, Uint8) -> analysis image (W/f square, Float32 RGB), box average. */
export function downscale(rgb, W, f, x0 = 0, y0 = 0, stride = W, rows = W) {
  const A = W / f, out = new Float32Array(A * A * 3), n = f * f;
  for (let y = 0; y < A; y++) for (let x = 0; x < A; x++) {
    let r = 0, g = 0, b = 0;
    for (let dy = 0; dy < f; dy++) {
      const yy = y0 + y * f + dy;
      if (yy >= rows) continue;
      for (let dx = 0; dx < f; dx++) { const q = (yy * stride + x0 + x * f + dx) * 3; r += rgb[q]; g += rgb[q + 1]; b += rgb[q + 2]; }
    }
    const o = (y * A + x) * 3; out[o] = r / n; out[o + 1] = g / n; out[o + 2] = b / n;
  }
  return out;
}
/** Binary mask (W x W) -> share per analysis pixel. */
export function downscaleMask(m, W, f) {
  const A = W / f, out = new Float32Array(A * A);
  for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) if (m[y * W + x]) out[((y / f) | 0) * A + ((x / f) | 0)] += 1 / (f * f);
  return out;
}

let _b1Tmp = new Float32Array(0);
let _b1Col = new Float64Array(0);

function boxBlur1(src, A, r) {
  const nPx = A * A;
  if (_b1Tmp.length < nPx) _b1Tmp = new Float32Array(nPx);
  if (_b1Col.length < A) _b1Col = new Float64Array(A);
  const tmp = _b1Tmp, colSum = _b1Col;
  const out = new Float32Array(nPx);
  const invFull = 1 / (2 * r + 1);
  const xInit = Math.min(r, A);
  const xLeftEnd = Math.min(A, r);
  const xMidEnd = Math.max(xLeftEnd, A - r);

  // Horizontal pass
  for (let y = 0; y < A; y++) {
    const ro = y * A;
    let s = 0;
    for (let x = 0; x < xInit; x++) s += src[ro + x];
    for (let x = 0; x < xLeftEnd; x++) {
      const hi = x + r;
      if (hi < A) s += src[ro + hi];
      const cnt = (hi < A ? hi : A - 1) + 1;
      tmp[ro + x] = s / cnt;
    }
    for (let x = xLeftEnd; x < xMidEnd; x++) {
      s += src[ro + x + r];
      tmp[ro + x] = s * invFull;
      s -= src[ro + x - r];
    }
    for (let x = xMidEnd; x < A; x++) {
      const lo = x - r;
      const cnt = A - (lo > 0 ? lo : 0);
      tmp[ro + x] = s / cnt;
      if (lo >= 0) s -= src[ro + lo];
    }
  }

  // Vertical pass: row-major (y outer, x inner) with L1-resident colSum
  const yInit = Math.min(r, A);
  colSum.fill(0, 0, A);
  for (let y = 0; y < yInit; y++) {
    const ro = y * A;
    for (let x = 0; x < A; x++) colSum[x] += tmp[ro + x];
  }
  const yTopEnd = Math.min(A, r);
  const yMidEnd = Math.max(yTopEnd, A - r);
  for (let y = 0; y < yTopEnd; y++) {
    const outOff = y * A;
    const hi = y + r;
    const inv = 1 / ((hi < A ? hi : A - 1) + 1);
    if (hi < A) {
      const addOff = hi * A;
      for (let x = 0; x < A; x++) {
        const v = colSum[x] + tmp[addOff + x];
        out[outOff + x] = v * inv;
        colSum[x] = v;
      }
    } else {
      for (let x = 0; x < A; x++) out[outOff + x] = colSum[x] * inv;
    }
  }
  for (let y = yTopEnd; y < yMidEnd; y++) {
    const addOff = (y + r) * A, subOff = (y - r) * A, outOff = y * A;
    for (let x = 0; x < A; x++) {
      const v = colSum[x] + tmp[addOff + x];
      out[outOff + x] = v * invFull;
      colSum[x] = v - tmp[subOff + x];
    }
  }
  for (let y = yMidEnd; y < A; y++) {
    const outOff = y * A;
    const lo = y - r;
    const inv = 1 / (A - (lo > 0 ? lo : 0));
    if (lo >= 0) {
      const subOff = lo * A;
      for (let x = 0; x < A; x++) {
        const v = colSum[x];
        out[outOff + x] = v * inv;
        colSum[x] = v - tmp[subOff + x];
      }
    } else {
      for (let x = 0; x < A; x++) out[outOff + x] = colSum[x] * inv;
    }
  }
  return out;
}

export function lumaOf(img, A) {
  const l = new Float32Array(A * A);
  for (let p = 0; p < A * A; p++) l[p] = luma(img[p * 3], img[p * 3 + 1], img[p * 3 + 2]);
  return l;
}

/** Sobel of the (lightly blurred) luma: { gx, gy, mag }. */
export function sobel(img, A) {
  const g = boxBlur1(lumaOf(img, A), A, 1);
  const gx = new Float32Array(A * A), gy = new Float32Array(A * A), mag = new Float32Array(A * A);
  for (let y = 1; y < A - 1; y++) for (let x = 1; x < A - 1; x++) {
    const p = (dx, dy) => g[(y + dy) * A + x + dx];
    const a = p(1, -1) + 2 * p(1, 0) + p(1, 1) - p(-1, -1) - 2 * p(-1, 0) - p(-1, 1);
    const b = p(-1, 1) + 2 * p(0, 1) + p(1, 1) - p(-1, -1) - 2 * p(0, -1) - p(1, -1);
    const q = y * A + x;
    gx[q] = a; gy[q] = b; mag[q] = Math.hypot(a, b);
  }
  return { gx, gy, mag };
}

/** Pearson correlation of a(x, y) and b(x + sx, y + sy) over the window inside margin m. */
export function corrShift(a, b, A, sx, sy, m) {
  const w = A - 2 * m;
  if (w <= 0) return 0;
  const n = w * w, invN = 1 / n;
  let sa = 0, sb = 0, saa = 0, sbb = 0, sab = 0;
  for (let y = m; y < A - m; y++) {
    const ra = y * A, rb = (y + sy) * A + sx;
    for (let x = m; x < A - m; x++) {
      const va = a[ra + x], vb = b[rb + x];
      sa += va; sb += vb; saa += va * va; sbb += vb * vb; sab += va * vb;
    }
  }
  const ma = sa * invN, mb = sb * invN;
  const cov = sab * invN - ma * mb;
  const den = Math.sqrt(Math.max(1e-9, (saa * invN - ma * ma) * (sbb * invN - mb * mb)));
  return cov / den;
}

/** Best shift (sx, sy) in [-s, s]^2 so that b(x + sx, y + sy) matches a(x, y), and its correlation. */
export function alignSearch(a, b, A, s) {
  const w = A - 2 * s;
  if (w <= 0) return { c: 0, sx: 0, sy: 0 };
  const n = w * w, invN = 1 / n;
  // Pre-normalize a once outside the (2s+1)^2 shift loop
  let sa = 0, saa = 0;
  const aCent = new Float64Array(n);
  for (let y = 0; y < w; y++) {
    const ra = (y + s) * A + s, ro = y * w;
    for (let x = 0; x < w; x++) {
      const va = a[ra + x];
      aCent[ro + x] = va;
      sa += va;
      saa += va * va;
    }
  }
  const ma = sa * invN;
  const varA = saa * invN - ma * ma;
  for (let i = 0; i < n; i++) aCent[i] -= ma;

  let best = { c: -2, sx: 0, sy: 0 };
  for (let sy = -s; sy <= s; sy++) {
    for (let sx = -s; sx <= s; sx++) {
      let sb = 0, sbb = 0, sab = 0;
      for (let y = 0; y < w; y++) {
        const ro = y * w, rb = (y + s + sy) * A + s + sx;
        for (let x = 0; x < w; x++) {
          const vb = b[rb + x];
          sb += vb;
          sbb += vb * vb;
          sab += aCent[ro + x] * vb;
        }
      }
      const mb = sb * invN;
      const cov = sab * invN;
      const den = Math.sqrt(Math.max(1e-9, varA * (sbb * invN - mb * mb)));
      const c = cov / den;
      if (c > best.c + 1e-9 || (Math.abs(c - best.c) <= 1e-9 && Math.abs(sx) + Math.abs(sy) < Math.abs(best.sx) + Math.abs(best.sy))) {
        best = { c, sx, sy };
      }
    }
  }
  return best;
}

/** Magnitude-weighted mean of cos(2 x orientation difference) at shift (sx, sy): 1 same edges, 0 unrelated, -1 crossed. */
export function orientationAgreement(ga, gb, A, sx, sy, m) {
  let num = 0, den = 0;
  for (let y = m; y < A - m; y++) for (let x = m; x < A - m; x++) {
    const p = y * A + x, q = (y + sy) * A + x + sx;
    const ax = ga.gx[p], ay = ga.gy[p], bx = gb.gx[q], by = gb.gy[q];
    const na = ax * ax + ay * ay, nb = bx * bx + by * by;
    if (na < 1 || nb < 1) continue;
    const d = ax * bx + ay * by, c = ax * by - ay * bx;
    const w = Math.sqrt(Math.sqrt(na * nb));
    num += (w * (d * d - c * c)) / (na * nb); den += w;
  }
  return den > 0 ? num / den : 0;
}

/** Shifted copy: out(x, y) = src(x + sx, y + sy), edge-clamped; `ch` channels. */
export function shifted(src, A, sx, sy, ch = 1) {
  const out = new src.constructor(src.length);
  for (let y = 0; y < A; y++) {
    const yy = Math.min(A - 1, Math.max(0, y + sy));
    for (let x = 0; x < A; x++) {
      const xx = Math.min(A - 1, Math.max(0, x + sx));
      for (let c = 0; c < ch; c++) out[(y * A + x) * ch + c] = src[(yy * A + xx) * ch + c];
    }
  }
  return out;
}

/**
 * Colour classes of a photo (the 3D render or the satellite): water by hue and smoothness
 * (or the renderer's no-mesh background, which is open sea), vegetation by green hue, sand by
 * warm bright colour, dark, and built-up (roofs, roads, bare ground) for the rest.
 * `valid` (optional) marks pixels with data; others get class `other` and are ignored later.
 */
export function classifyPhoto(img, A, cfg, { background = null, valid = null } = {}) {
  const pc = cfg.photo_classes, l = lumaOf(img, A);
  const m1 = boxBlur1(l, A, 2), sq = new Float32Array(A * A);
  for (let p = 0; p < A * A; p++) sq[p] = l[p] * l[p];
  const m2 = boxBlur1(sq, A, 2);
  const cls = new Uint8Array(A * A);
  const waterVarMax = pc.water_std_max * pc.water_std_max;
  const sandVarMax = waterVarMax * 4;
  for (let p = 0; p < A * A; p++) {
    if (valid && !valid[p]) continue;
    const p3 = p * 3;
    const r = img[p3], g = img[p3 + 1], b = img[p3 + 2];
    if (background && Math.abs(r - background[0]) <= pc.background_tolerance && Math.abs(g - background[1]) <= pc.background_tolerance && Math.abs(b - background[2]) <= pc.background_tolerance) { cls[p] = CLS.water; continue; }
    const L = l[p];
    if (L <= pc.dark_luma_max) { cls[p] = CLS.dark; continue; }
    // Inline hueSat without per-pixel array allocation
    const mx = r > g ? (r > b ? r : b) : (g > b ? g : b);
    const mn = r < g ? (r < b ? r : b) : (g < b ? g : b);
    const d = mx - mn;
    let h = 0, s = 0;
    if (mx > 0 && d > 0) {
      h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
      h *= 60;
      if (h < 0) h += 360;
      s = d / mx;
    }
    const variance = m2[p] - m1[p] * m1[p];
    if (h >= pc.water_hue_min && h <= pc.water_hue_max && s >= pc.water_sat_min && L <= pc.water_luma_max && variance <= waterVarMax) cls[p] = CLS.water;
    else if (h >= pc.veg_hue_min && h <= pc.veg_hue_max && s >= pc.veg_sat_min && g >= r) cls[p] = CLS.veg;
    else if (r >= g && g >= b - 4 && r - b >= pc.sand_rb_min && L >= pc.sand_luma_min && variance <= sandVarMax) cls[p] = CLS.sand;
    else cls[p] = CLS.built;
  }
  return cls;
}

/** Colour classes of our drawing, with the style's colour rules (water.mjs, audit.mjs). */
export function classifyDrawing(img, A) {
  const cls = new Uint8Array(A * A);
  for (let p = 0; p < A * A; p++) {
    const r = img[p * 3], g = img[p * 3 + 1], b = img[p * 3 + 2];
    if (isBlack(r, g, b)) cls[p] = CLS.dark;
    else if (isWater(r, g, b) || isSurf(r, g, b)) cls[p] = CLS.water;
    else if (g > r + 6 && g > b + 6) cls[p] = CLS.veg;
    else if (isSand(r, g, b)) cls[p] = CLS.sand;
    else cls[p] = CLS.built;
  }
  return cls;
}

/** Per block (B x B px): class shares (NCLS each), mean edge magnitude, valid share. */
export function blockStats(cls, mag, A, B, valid = null) {
  const NB = A / B, frac = new Float32Array(NB * NB * NCLS), edge = new Float32Array(NB * NB), cover = new Float32Array(NB * NB);
  for (let by = 0; by < NB; by++) for (let bx = 0; bx < NB; bx++) {
    const k = by * NB + bx;
    let n = 0, e = 0;
    for (let y = by * B; y < (by + 1) * B; y++) for (let x = bx * B; x < (bx + 1) * B; x++) {
      const p = y * A + x;
      if (valid && !valid[p]) continue;
      n++; frac[k * NCLS + cls[p]]++; e += mag[p];
    }
    cover[k] = n / (B * B);
    if (n) { for (let c = 0; c < NCLS; c++) frac[k * NCLS + c] /= n; edge[k] = e / n; }
  }
  return { NB, frac, edge, cover };
}

const natural = (f, k) => f[k * NCLS + CLS.water] + f[k * NCLS + CLS.veg] + f[k * NCLS + CLS.sand];

/** Land/water agreement of two block sets: share of blocks, decisive on both sides, that agree. */
function landWater(a, b, cfg, weight = null) {
  const t = cfg.blocks;
  let agree = 0, n = 0, drawWet = 0, drawDry = 0;
  for (let k = 0; k < a.NB * a.NB; k++) {
    if (a.cover[k] < 0.5 || b.cover[k] < 0.5) continue;
    const wa = a.frac[k * NCLS + CLS.water], wb = b.frac[k * NCLS + CLS.water];
    const da = wa >= t.water_min ? 1 : wa <= t.land_max_water ? 0 : -1, db = wb >= t.water_min ? 1 : wb <= t.land_max_water ? 0 : -1;
    if (da < 0 || db < 0) continue;
    const w = weight ? weight[k] : 1;
    n += w;
    if (da === db) agree += w; else if (db === 1) drawWet += w; else drawDry += w;
  }
  return n > 0 ? { agreement: agree / n, water_invented: drawWet / n, water_missing: drawDry / n, blocks: n } : { agreement: null, water_invented: null, water_missing: null, blocks: 0 };
}

/** Soft IoU of a class over blocks: sum of min shares / sum of max shares. */
function classIou(a, b, c, weight = null) {
  let mn = 0, mx = 0;
  for (let k = 0; k < a.NB * a.NB; k++) {
    if (a.cover[k] < 0.5 || b.cover[k] < 0.5) continue;
    const w = weight ? weight[k] : 1, fa = a.frac[k * NCLS + c], fb = b.frac[k * NCLS + c];
    mn += w * Math.min(fa, fb); mx += w * Math.max(fa, fb);
  }
  return mx > 0.5 ? mn / mx : null; // less than half a block of the class on both sides: no evidence
}

const share = (s, c) => { let v = 0, n = 0; for (let k = 0; k < s.NB * s.NB; k++) if (s.cover[k] >= 0.5) { v += s.frac[k * NCLS + c]; n++; } return n ? v / n : 0; };

/**
 * Compare a drawing with its photo. Inputs are analysis images (A x A Float32 RGB):
 * `render` (the 3D render's core), `drawing` (our stylized core), optional `sat` (2D satellite
 * warped to our image plane) with its `satValid` mask, optional `roads` (OSM road share per
 * analysis px). Returns numbers only.
 */
export function comparePhoto({ render, drawing, A, cfg, background = null, sat = null, satValid = null, roads = null }) {
  const B = cfg.analysis.block_px, S = cfg.analysis.max_shift_px, f = cfg.analysis.downscale, th = cfg.thresholds, e = cfg.edges, bt = cfg.blocks;
  const gr = sobel(render, A), gd = sobel(drawing, A);
  const best = alignSearch(gr.mag, gd.mag, A, S);
  const structure0 = corrShift(gr.mag, gd.mag, A, 0, 0, S);
  const orientation = orientationAgreement(gr, gd, A, best.sx, best.sy, S);
  // classes, the drawing moved onto the render by the best shift
  const clsR = classifyPhoto(render, A, cfg, { background });
  const clsD0 = classifyDrawing(drawing, A);
  const clsD = shifted(clsD0, A, best.sx, best.sy), magD = shifted(gd.mag, A, best.sx, best.sy);
  const bR = blockStats(clsR, gr.mag, A, B), bD = blockStats(clsD, magD, A, B);
  const lw = landWater(bR, bD, cfg);
  const classes = {};
  for (const [name, c] of [["vegetation", CLS.veg], ["built", CLS.built], ["sand", CLS.sand], ["water", CLS.water]]) {
    classes[name] = { render: r3(share(bR, c)), drawing: r3(share(bD, c)), iou: r3(classIou(bR, bD, c)) };
  }
  // class agreement: 1 - total variation of the class shares, mean over blocks
  let ca = 0, cn = 0;
  for (let k = 0; k < bR.NB * bR.NB; k++) {
    let tv = 0;
    for (const c of [CLS.water, CLS.veg, CLS.sand, CLS.built]) tv += Math.abs(bR.frac[k * NCLS + c] - bD.frac[k * NCLS + c]);
    ca += 1 - tv / 2; cn++;
  }
  const classAgreement = cn ? ca / cn : null;
  // invented: built-up structure in the drawing where the photo is natural and flat; missing: the reverse
  let invented = 0, missing = 0;
  const NBB = bR.NB * bR.NB;
  for (let k = 0; k < NBB; k++) {
    const dBuilt = bD.frac[k * NCLS + CLS.built], rBuilt = bR.frac[k * NCLS + CLS.built];
    const rNat = natural(bR.frac, k), dNat = natural(bD.frac, k);
    if (bD.edge[k] >= e.rich_min && dBuilt >= bt.built_min && ((rBuilt <= bt.built_max_natural && rNat >= bt.natural_min) || bR.edge[k] <= e.flat_max)) invented++;
    else if (bR.edge[k] >= e.rich_min && rBuilt >= bt.built_min && dBuilt <= bt.built_max_natural && dNat >= bt.natural_min && bD.edge[k] <= e.rich_min) missing++;
  }
  // dark blotches: solid black in the drawing where the photo is not dark
  const blackD = new Float32Array(A * A);
  for (let p = 0; p < A * A; p++) blackD[p] = clsD[p] === CLS.dark ? 1 : 0;
  const solid = boxBlur1(blackD, A, 2), lR = lumaOf(render, A);
  let dark = 0;
  for (let p = 0; p < A * A; p++) if (solid[p] > 0.6 && clsD[p] === CLS.dark && lR[p] > cfg.photo_classes.dark_luma_max + 20) dark++;
  const out = {
    structure: r3(best.c), structure_unaligned: r3(structure0), orientation: r3(orientation),
    shift_px: [best.sx * f, best.sy * f],
    land_water: r3(lw.agreement), water_invented: r3(lw.water_invented), water_missing: r3(lw.water_missing),
    class_agreement: r3(classAgreement), classes,
    invented: r4(invented / NBB), missing: r4(missing / NBB), dark: r4(dark / (A * A)),
    render_background: r3(background ? backgroundShare(render, A, background, cfg) : 0),
  };
  // OSM roads: share of road pixels that look like a road (not water, vegetation or dark) on each side
  if (roads) {
    let n = 0, okD = 0, okR = 0;
    const roadLike = (cls) => cls === CLS.built || cls === CLS.sand;
    for (let p = 0; p < A * A; p++) {
      if (roads[p] < 0.5) continue;
      n++;
      if (roadLike(clsD0[p])) okD++;
      if (roadLike(clsR[p])) okR++;
    }
    const shareRoad = n / (A * A);
    out.roads = { share: r4(shareRoad), drawing: n ? r3(okD / n) : null, render: n ? r3(okR / n) : null };
  }
  // satellite: ground layout only; blocks dense with edges (buildings that lean at 45°) count less
  if (sat) {
    const clsS = classifyPhoto(sat, A, cfg, { valid: satValid });
    const gs = sobel(sat, A);
    const bS = blockStats(clsS, gs.mag, A, B, satValid), bD0 = blockStats(clsD0, gd.mag, A, B);
    const w = new Float32Array(bS.NB * bS.NB);
    for (let k = 0; k < w.length; k++) w[k] = 1 / (1 + (bS.edge[k] / cfg.satellite.edge_down_weight) ** 2);
    const slw = landWater(bS, bD0, cfg, w);
    let cover = 0;
    for (let k = 0; k < bS.NB * bS.NB; k++) cover += bS.cover[k];
    out.satellite = {
      coverage: r3(cover / (bS.NB * bS.NB)), land_water: r3(slw.agreement), water_invented: r3(slw.water_invented), water_missing: r3(slw.water_missing),
      vegetation: r3(classIou(bS, bD0, CLS.veg, w)), vegetation_sat: r3(share(bS, CLS.veg)), water_sat: r3(share(bS, CLS.water)),
    };
  }
  return out;
}

function backgroundShare(img, A, bg, cfg) {
  const t = cfg.photo_classes.background_tolerance;
  let n = 0;
  for (let p = 0; p < A * A; p++) if (Math.abs(img[p * 3] - bg[0]) <= t && Math.abs(img[p * 3 + 1] - bg[1]) <= t && Math.abs(img[p * 3 + 2] - bg[2]) <= t) n++;
  return n / (A * A);
}

/** Combined score (higher is worse) and the reasons, from comparePhoto's metrics. */
export function scoreMetrics(m, cfg) {
  const th = cfg.thresholds, w = cfg.weights, reasons = [];
  // a near-empty render (open sea without mesh) has no structure to match: no structure deficit or tests
  const flatPhoto = (m.render_background ?? 0) > 0.8;
  // a cell that OSM says is mostly water is drawn as procedural sea at stitch time (#140): its waves
  // can't match the photo's, so structure, orientation, shift, land/water and class tests don't apply;
  // dark blotches and invented land still do (calibration 46210159025: x0_y2, x1_y2, x2_y2)
  const waterCell = (m.osm_water_share ?? 0) >= (th.water_cell_osm_share ?? 0.5);
  const noStructure = flatPhoto || waterCell;
  // satellite metrics count only when the warped tiles cover enough of the core (the 2D cap can leave a sliver)
  const sat = m.satellite && (m.satellite.coverage ?? 0) >= (cfg.satellite.min_coverage ?? 0.5) ? m.satellite : null;
  const parts = {
    structure: noStructure ? 0 : 1 - clamp01((m.structure ?? 0) / (2 * th.structure_min)),
    land_water: m.land_water === null || waterCell ? 0 : 1 - m.land_water,
    class_agreement: m.class_agreement === null || waterCell ? 0 : 1 - m.class_agreement,
    invented: m.invented, missing: waterCell ? 0 : m.missing, dark: m.dark,
    road: m.roads && m.roads.share >= cfg.roads.min_road_share && m.roads.drawing !== null ? Math.max(0, (m.roads.render ?? 0) - m.roads.drawing) : 0,
    sat_land_water: sat?.land_water === null || sat?.land_water === undefined ? 0 : 1 - sat.land_water,
    sat_vegetation: sat?.vegetation === null || sat?.vegetation === undefined ? 0 : 1 - sat.vegetation,
  };
  const score = Object.entries(w).reduce((s, [k, v]) => s + v * (parts[k] || 0), 0);
  if (!noStructure && m.structure !== null && m.structure < th.structure_min) reasons.push("structure");
  if (!noStructure && m.orientation !== null && m.orientation < th.orientation_min) reasons.push("orientation");
  if (!noStructure && Math.max(Math.abs(m.shift_px[0]), Math.abs(m.shift_px[1])) > th.shift_max_px) reasons.push("shift");
  if (!waterCell && m.land_water !== null && m.land_water < th.land_water_min) reasons.push(m.water_invented >= m.water_missing ? "water_invented" : "water_missing");
  if (!waterCell && m.class_agreement !== null && m.class_agreement < th.class_agreement_min) reasons.push("classes");
  if (m.invented > th.invented_max) reasons.push("invented");
  if (!waterCell && m.missing > th.missing_max) reasons.push("missing");
  if (m.dark > th.dark_max) reasons.push("dark");
  // houses where OSM has no road at all (#178): invented settlements; not in sea cells (beach kiosks)
  if (!waterCell && m.settlement && m.settlement.roofs >= (th.roofs_no_road_min ?? Infinity) && m.settlement.road <= (th.no_road_max ?? 0)) reasons.push("roofs_no_road");
  if (m.roads && m.roads.share >= cfg.roads.min_road_share && m.roads.drawing !== null && m.roads.drawing < th.road_agreement_min && (m.roads.render ?? 0) >= m.roads.drawing + 0.2) reasons.push("roads");
  if (sat?.land_water !== null && sat?.land_water !== undefined && sat.land_water < th.sat_land_water_min) reasons.push("sat_land_water");
  if (sat?.vegetation !== null && sat?.vegetation !== undefined && sat.vegetation < th.sat_vegetation_min) reasons.push("sat_vegetation");
  return { score: +score.toFixed(4), parts: Object.fromEntries(Object.entries(parts).map(([k, v]) => [k, r4(v)])), reasons, suspect: reasons.length > 0 };
}

/** Metrics that calibration reports, with their direction: "min" = higher is better. */
export const CALIBRATED = {
  structure: ["structure_min", "min"], orientation: ["orientation_min", "min"], land_water: ["land_water_min", "min"],
  class_agreement: ["class_agreement_min", "min"], invented: ["invented_max", "max"], missing: ["missing_max", "max"], dark: ["dark_max", "max"],
  "satellite.land_water": ["sat_land_water_min", "min"], "satellite.vegetation": ["sat_vegetation_min", "min"],
};
const pick = (o, k) => k.split(".").reduce((v, x) => (v == null ? v : v[x]), o);

/**
 * Suggested thresholds from known-good and known-bad samples ({ metrics }): per metric, the
 * midpoint between the worst good value and the best bad value when they separate, else
 * just inside the good range (5th percentile of good), marked as overlapping.
 */
export function suggestThresholds(good, bad, cfg) {
  const out = {};
  for (const [metric, [key, dir]] of Object.entries(CALIBRATED)) {
    const gv = good.map((s) => pick(s.metrics, metric)).filter(Number.isFinite).sort((a, b) => a - b);
    const bv = bad.map((s) => pick(s.metrics, metric)).filter(Number.isFinite).sort((a, b) => a - b);
    if (!gv.length) { out[key] = { current: cfg.thresholds[key], suggested: null, note: "no good samples" }; continue; }
    const worstGood = dir === "min" ? gv[0] : gv.at(-1);
    const q = (arr, t) => arr[Math.min(arr.length - 1, Math.max(0, Math.round(t * (arr.length - 1))))];
    let suggested, separable = null;
    if (bv.length) {
      const bestBad = dir === "min" ? bv.at(-1) : bv[0];
      separable = dir === "min" ? bestBad < worstGood : bestBad > worstGood;
      suggested = separable ? (worstGood + bestBad) / 2 : dir === "min" ? q(gv, 0.05) : q(gv, 0.95);
    } else suggested = dir === "min" ? worstGood * 0.9 : worstGood * 1.1 + 1e-4;
    out[key] = { metric, direction: dir, current: cfg.thresholds[key], suggested: r4(suggested), separable, good: gv.map(r4), bad: bv.map(r4) };
  }
  return out;
}
