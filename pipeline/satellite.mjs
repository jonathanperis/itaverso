// Google 2D satellite for the photo audit (#149, ADR-001 amendment): Map Tiles API 2D Tiles
// with a `satellite` session, reprojected into our image plane at h = 0 with the grid maths.
//
// Guardrails: tiles are held in memory only (a small LRU, never written to disk, logged or
// uploaded) and are gone when the job ends; every request is counted, and past `cap` tile
// requests nothing more is fetched. The key is masked in every message.
//
// Pricing (checked 2026-11-28, developers.google.com/maps/billing-and-pricing/pricing):
// SKU "Map Tiles API: 2D Map Tiles", billed per request that returns a tile, 100,000 free a
// month, then $0.60 per 1,000 (100k-1M). Session token requests are not billed. Quota:
// 15,000 2D tile requests per project per day, 6,000 per minute.
import sharp from "sharp";
import { CELL_PX, LON0, LAT0, lonlatToPx } from "./grid.mjs";

const R = 6378137;

/**
 * Inverse of the grid projection at height h: canvas px (X, Y) -> [lon, lat]. Newton on
 * lonlatToPx with a numeric Jacobian, so it is exact to the forward maths (earth curvature
 * included), from a start `guess`.
 */
export function pxToLonLat(X, Y, h = 0, guess = null) {
  let [lon, lat] = guess || [LON0, LAT0];
  for (let it = 0; it < 8; it++) {
    const [x, y] = lonlatToPx(lon, lat, h);
    const ex = X - x, ey = Y - y;
    if (Math.abs(ex) < 1e-3 && Math.abs(ey) < 1e-3) break;
    const d = 1e-6;
    const [x1, y1] = lonlatToPx(lon + d, lat, h), [x2, y2] = lonlatToPx(lon, lat + d, h);
    const a = (x1 - x) / d, b = (x2 - x) / d, c = (y1 - y) / d, e = (y2 - y) / d;
    const det = a * e - b * c;
    lon += (e * ex - b * ey) / det; lat += (-c * ex + a * ey) / det;
  }
  return [lon, lat];
}

/** Web Mercator global pixel (256 px tiles) at zoom z. */
export function lonLatToMerc(lon, lat, z) {
  const n = 256 * 2 ** z, s = Math.sin((lat * Math.PI) / 180);
  return [((lon + 180) / 360) * n, (0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * n];
}
export function mercToLonLat(px, py, z) {
  const n = 256 * 2 ** z;
  return [(px / n) * 360 - 180, (Math.atan(Math.sinh(Math.PI * (1 - (2 * py) / n))) * 180) / Math.PI];
}
/** Ground metres per Mercator px at a latitude. */
export const mercMpp = (lat, z) => (2 * Math.PI * R * Math.cos((lat * Math.PI) / 180)) / (256 * 2 ** z);

/**
 * Mercator px of every analysis pixel of the core of cell (i, j): A x A, each analysis px
 * `f` canvas px wide. Exact inverse on a 9 x 9 grid of control points, bilinear between
 * (the projection is smooth to well under a pixel over 224 m).
 */
export function coreToMerc(i, j, A, f, z) {
  const X0 = i * CELL_PX - CELL_PX / 2, Y0 = j * CELL_PX - CELL_PX / 2, G = 8, step = A / G;
  const ctrl = [];
  let guess = null;
  for (let gy = 0; gy <= G; gy++) for (let gx = 0; gx <= G; gx++) {
    const ll = pxToLonLat(X0 + gx * step * f, Y0 + gy * step * f, 0, guess);
    guess = ll;
    ctrl.push(lonLatToMerc(ll[0], ll[1], z));
  }
  const mx = new Float64Array(A * A), my = new Float64Array(A * A);
  for (let y = 0; y < A; y++) for (let x = 0; x < A; x++) {
    const u = (x + 0.5) / step, v = (y + 0.5) / step;
    const gx = Math.min(G - 1, Math.floor(u)), gy = Math.min(G - 1, Math.floor(v)), tu = u - gx, tv = v - gy;
    const c = (a, b) => ctrl[(gy + b) * (G + 1) + gx + a];
    for (const [k, arr] of [[0, mx], [1, my]]) {
      arr[y * A + x] = (1 - tv) * ((1 - tu) * c(0, 0)[k] + tu * c(1, 0)[k]) + tv * ((1 - tu) * c(0, 1)[k] + tu * c(1, 1)[k]);
    }
  }
  return { mx, my };
}

/** Tile indices covering a set of Mercator px. */
export function tilesCovering(mx, my) {
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (let k = 0; k < mx.length; k++) { x0 = Math.min(x0, mx[k]); x1 = Math.max(x1, mx[k]); y0 = Math.min(y0, my[k]); y1 = Math.max(y1, my[k]); }
  const out = [];
  for (let ty = Math.floor(y0 / 256); ty <= Math.floor(y1 / 256); ty++) for (let tx = Math.floor(x0 / 256); tx <= Math.floor(x1 / 256); tx++) out.push([tx, ty]);
  return out;
}

/**
 * Satellite of the core of (i, j) in our image plane: { img (A x A Float32 RGB), valid }.
 * `getTile(z, x, y)` resolves to raw 256 x 256 x 3 pixels or null. Ground at h = 0: tall
 * objects lean in our view and not in the satellite, which the metrics down-weight.
 */
export async function warpSatellite(i, j, A, f, z, getTile) {
  const { mx, my } = coreToMerc(i, j, A, f, z);
  const coords = tilesCovering(mx, my);
  const fetched = await Promise.all(coords.map(([tx, ty]) => getTile(z, tx, ty)));
  const tiles = new Map();
  for (let k = 0; k < coords.length; k++) tiles.set(`${coords[k][0]},${coords[k][1]}`, fetched[k]);
  const img = new Float32Array(A * A * 3), valid = new Uint8Array(A * A);
  const sampleAt = (X, Y) => {
    const tx = Math.floor(X / 256), ty = Math.floor(Y / 256), t = tiles.get(`${tx},${ty}`);
    if (!t) return -1;
    const x = Math.min(255, Math.max(0, Math.floor(X - tx * 256))), y = Math.min(255, Math.max(0, Math.floor(Y - ty * 256)));
    return (y * 256 + x) * 3;
  };
  for (let p = 0; p < A * A; p++) {
    // box sample of the analysis px footprint (about 2 x 2 Mercator px at z 18)
    const x = mx[p], y = my[p];
    const k0 = sampleAt(x - 0.5, y - 0.5);
    const k1 = k0 >= 0 ? sampleAt(x + 0.5, y - 0.5) : -1;
    const k2 = k1 >= 0 ? sampleAt(x - 0.5, y + 0.5) : -1;
    const k3 = k2 >= 0 ? sampleAt(x + 0.5, y + 0.5) : -1;
    if (k3 < 0) { valid[p] = 0; continue; }
    const t0 = tiles.get(`${Math.floor((x - 0.5) / 256)},${Math.floor((y - 0.5) / 256)}`);
    const t1 = tiles.get(`${Math.floor((x + 0.5) / 256)},${Math.floor((y - 0.5) / 256)}`);
    const t2 = tiles.get(`${Math.floor((x - 0.5) / 256)},${Math.floor((y + 0.5) / 256)}`);
    const t3 = tiles.get(`${Math.floor((x + 0.5) / 256)},${Math.floor((y + 0.5) / 256)}`);
    const p3 = p * 3;
    img[p3] = (t0[k0] + t1[k1] + t2[k2] + t3[k3]) * 0.25;
    img[p3 + 1] = (t0[k0 + 1] + t1[k1 + 1] + t2[k2 + 1] + t3[k3 + 1]) * 0.25;
    img[p3 + 2] = (t0[k0 + 2] + t1[k1 + 2] + t2[k2 + 2] + t3[k3 + 2]) * 0.25;
    valid[p] = 1;
  }
  return { img, valid };
}

/**
 * Capped Map Tiles API client for satellite tiles. `fetchImpl` and `mockTile` exist for tests
 * and mock mode. Counts: sessions (createSession calls, not billed), tiles (tile requests,
 * billed), aborted (refused by the cap), failed (HTTP errors).
 */
export function satelliteClient({ key, cap, log = console.log, fetchImpl = fetch, mockTile = null, lru = 512 }) {
  const mask = (s) => (key ? String(s).split(key).join("***") : String(s));
  const counts = { sessions: 0, tiles: 0, aborted: 0, failed: 0, cache_hits: 0 };
  const cache = new Map();
  let session = null, sessionPromise = null, disabled = false;
  async function createSession() {
    counts.sessions++;
    const resp = await fetchImpl(`https://tile.googleapis.com/v1/createSession?key=${key}`, {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ mapType: "satellite", language: "en-US", region: "US" }), signal: AbortSignal.timeout(30000),
    });
    const json = await resp.json().catch(() => ({}));
    if (!resp.ok || !json.session) throw new Error(`createSession ${resp.status}: ${mask(JSON.stringify(json).slice(0, 200))}`);
    return json.session;
  }
  async function getSession() {
    if (session) return session;
    if (!sessionPromise) {
      sessionPromise = createSession().then(
        (s) => { session = s; return s; },
        (e) => { sessionPromise = null; throw e; },
      );
    }
    return sessionPromise;
  }
  async function tile(z, x, y) {
    const k = `${z}/${x}/${y}`;
    if (cache.has(k)) { counts.cache_hits++; const v = cache.get(k); cache.delete(k); cache.set(k, v); return v; }
    if (disabled) return null;
    if (counts.tiles >= cap) { counts.aborted++; return null; }
    counts.tiles++; // counted before the request, so the cap holds
    let px = null;
    try {
      if (mockTile) px = await mockTile(z, x, y);
      else {
        const s = await getSession();
        const resp = await fetchImpl(`https://tile.googleapis.com/v1/2dtiles/${z}/${x}/${y}?session=${s}&key=${key}`, { signal: AbortSignal.timeout(30000) });
        if (!resp.ok) throw new Error(`2dtiles ${resp.status}`);
        const buf = Buffer.from(await resp.arrayBuffer());
        px = await sharp(buf).removeAlpha().resize(256, 256, { fit: "fill" }).raw().toBuffer();
      }
    } catch (e) {
      counts.failed++;
      log(`satellite tile ${k}: ${mask(e?.message || e).slice(0, 200)}`);
      // Google refusing (quota, billing, key): stop asking
      if (counts.failed >= 10) { disabled = true; log("satellite: 10 failed requests, satellite pass stopped for this run"); }
      return null;
    }
    cache.set(k, px);
    if (cache.size > lru) cache.delete(cache.keys().next().value);
    return px;
  }
  return { counts, tile, get disabled() { return disabled; }, clear() { cache.clear(); } };
}
