// In-job checks (ADR-003 section 5, initial version). They compare the stylized frame
// with the transient base render while it still exists, and return numbers only; no
// pixels of the render are kept. Thresholds come from env so Phase 2 can tune them.
import sharp from "sharp";

const S = 256; // analysis size (4x downscale of the 1024 px frame)

async function gray(buf) {
  const { data } = await sharp(buf).removeAlpha().resize(S, S, { fit: "fill" }).blur(1).greyscale().raw().toBuffer({ resolveWithObject: true });
  return data;
}

function sobel(g) {
  const e = new Float32Array(S * S);
  for (let y = 1; y < S - 1; y++) for (let x = 1; x < S - 1; x++) {
    const p = (dx, dy) => g[(y + dy) * S + x + dx];
    const gx = p(1, -1) + 2 * p(1, 0) + p(1, 1) - p(-1, -1) - 2 * p(-1, 0) - p(-1, 1);
    const gy = p(-1, 1) + 2 * p(0, 1) + p(1, 1) - p(-1, -1) - 2 * p(0, -1) - p(1, -1);
    e[y * S + x] = Math.hypot(gx, gy);
  }
  return e;
}

// Precompute mean-centered window of `a` once for repeated shift correlations.
function prepCorr(a, m = 12) {
  const w = S - 2 * m;
  if (w <= 0) return null;
  const n = w * w, invN = 1 / n;
  const aCent = new Float64Array(n);
  let sa = 0, saa = 0;
  for (let y = 0; y < w; y++) {
    const ra = (y + m) * S + m, ro = y * w;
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
  return { aCent, varA, w, invN, m };
}

function corrPrepped(pa, b, sx, sy) {
  if (!pa) return 0;
  const { aCent, varA, w, invN, m } = pa;
  let sb = 0, sbb = 0, sab = 0;
  for (let y = 0; y < w; y++) {
    const ro = y * w, rb = (y + m + sy) * S + m + sx;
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
  return cov / den;
}

// Share of pixels that look like the style's sea (teal/turquoise, fairly saturated).
async function seaShare(buf) {
  const { data } = await sharp(buf).removeAlpha().resize(S, S, { fit: "fill" }).raw().toBuffer({ resolveWithObject: true });
  let n = 0;
  for (let k = 0; k < data.length; k += 3) {
    const r = data[k] / 255, g = data[k + 1] / 255, b = data[k + 2] / 255;
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    if (mx < 0.3 || d / mx < 0.3) continue;
    let h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    h *= 60; if (h < 0) h += 360;
    if (h >= 165 && h <= 200) n++;
  }
  return n / (S * S);
}

export const thresholds = () => ({
  geometryMin: Number(process.env.CHECK_GEOMETRY_MIN ?? 0.15),
  shiftMaxPx: Number(process.env.CHECK_SHIFT_MAX_PX ?? 8),
  referenceCopyMax: Number(process.env.CHECK_REFERENCE_COPY_MAX ?? 0.5),
  // on 32 px block means after tone match (seams.mjs overlapMad); ADR-003 started
  // from 40 on raw pixels, which mostly measures redrawn detail, not visible seams
  seamMadMax: Number(process.env.CHECK_SEAM_MAD_MAX ?? 20),
});

/** Geometry and framing of `out` against the base render `base` (both encoded images).
 *  With `ref` (the style reference), also how closely `out` copies the reference. */
export async function checkFrame(base, out, ref = null) {
  const t = thresholds();
  const meta = await sharp(out).metadata();
  const r = { width: meta.width, height: meta.height, reasons: [] };
  if (!meta.width || meta.width !== meta.height) { r.reasons.push("not_square"); return r; }
  const eb = sobel(await gray(base)), eo = sobel(await gray(out));
  const pb = prepCorr(eb);
  r.geometry = +corrPrepped(pb, eo, 0, 0).toFixed(3);
  let best = { c: -2, sx: 0, sy: 0 };
  for (let sy = -6; sy <= 6; sy++) for (let sx = -6; sx <= 6; sx++) {
    const c = corrPrepped(pb, eo, sx, sy);
    if (c > best.c) best = { c, sx, sy };
  }
  const f = meta.width / S;
  r.shiftPx = [best.sx * f, best.sy * f];
  r.geometryBest = +best.c.toFixed(3);
  // logged only for now: sea-coloured share of the output (invented-water check needs a
  // water mask of the base, which a photo render does not give reliably; tune in Phase 2)
  r.seaShare = +(await seaShare(out)).toFixed(4);
  // Copy of the reference: with little structure in the base (open sea), the model has
  // returned the reference tile itself, edge for edge (#46). Best edge correlation with it:
  if (ref) {
    const pr = prepCorr(sobel(await gray(ref)));
    let c = -2;
    for (let sy = -6; sy <= 6; sy += 2) for (let sx = -6; sx <= 6; sx += 2) c = Math.max(c, corrPrepped(pr, eo, sx, sy));
    r.referenceCopy = +c.toFixed(3);
    if (r.referenceCopy > t.referenceCopyMax) r.reasons.push("reference_copy");
  }
  if (r.geometry < t.geometryMin) r.reasons.push("geometry");
  if (Math.max(Math.abs(r.shiftPx[0]), Math.abs(r.shiftPx[1])) > t.shiftMaxPx) r.reasons.push("framing");
  return r;
}
