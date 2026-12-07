// The beach shoreline for the viewer's tide layer (#61): crates/viewer/data/shore.bin.
//
// From OpenStreetMap only (no Google, no xAI, no drawn pixels):
//  - the line: OSM natural=coastline (tools/grid/cache/overpass1.json, the same cache osmwater.mjs
//    reads for the `osm-water-v4` composite), mainland ways only (closed islet rings are left
//    out), clipped to the map rectangle and resampled every STEP_M metres of ground;
//  - which of it is beach: the stretches where a natural=beach area (overpass5.json, from
//    tools/grid/query5.overpassql) lies just landward of the line. Rocky points, the river mouth's
//    jetty and seawalls are not beach and get no tide edge;
//  - how far the water may climb: along the landward normal, the distance to the first road
//    (pipeline/roads.json, centreline plus its drawing half-width) or building / pier footprint
//    (overpass5.json). The viewer never moves the edge past CLAMP_FRAC of that, nor past
//    `sand − CLAMP_MARGIN_M`, so it stays on the sand in front of the promenade.
//
// Output (little-endian), embedded by crates/viewer/src/tide.rs:
//   text header ending in "\n\0": magic "itaverso-shore 1", the source and the ODbL credit
//   u32 line count; per line: u32 point count, then per point 6 x f32:
//     x, y    pyramid px at z 8 (x right, y down; canvas px + (57792, 15680))
//     nx, ny  pyramid px per metre of ground towards the land, at this point
//     clamp   the furthest the water edge may move landward here, metres of ground
//     end     fade at a beach's ends: 0 at the end, 1 from END_FADE_M in
//
//   node pipeline/build_shore.mjs            # from the caches
//   node pipeline/build_shore.mjs --fetch    # download overpass5.json again (Overpass, free)
//
// The raw overpass5.json cache is not committed (like overpass4.json); shore.bin is.
// Data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { lonlatToPx, LAT0, CELL_PX } from "./grid.mjs";
import { beachLine } from "./beach.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "..");
const CACHE1 = path.join(root, "tools", "grid", "cache", "overpass1.json");
const CACHE5 = path.join(root, "tools", "grid", "cache", "overpass5.json");
const QUERY5 = path.join(root, "tools", "grid", "query5.overpassql");
const ROADS = path.join(here, "roads.json");
const OUT = path.join(root, "crates", "viewer", "data", "shore.bin");
const ENDPOINTS = ["https://overpass-api.de/api/interpreter", "https://overpass.private.coffee/api/interpreter"];

// pyramid px = canvas px - ORIGIN_PX (crates/shared/src/pyramid.rs); the map rectangle
export const ORIGIN = [57792, 15680];
export const RECT = [0, 0, 94976, 19712];
/** Output spacing along the shore, metres of ground. */
export const STEP_M = 25;
/** The obstacle search walks the landward normal this far, in this step, metres. */
const MAX_M = 160, RAY_STEP_M = 0.5;
/** Kept clear of a road's drawn edge or a building, metres (sidewalk, kiosks, the drawing's slack). */
export const CLAMP_MARGIN_M = 14;
/** The edge climbs at most this share of the sand in front of the first obstacle. */
export const CLAMP_FRAC = 0.45;
/** Never more than this, metres, whatever the beach. */
export const CLAMP_MAX_M = 40;
/** A point is beach when a natural=beach area covers the ground this far landward of the line. */
const BEACH_PROBE_M = [4, 12];
/** Beaches shorter than this are dropped; their ends fade over END_FADE_M. */
const MIN_RUN_M = 150, END_FADE_M = 60;
/** The clamp is smoothed over +-this many output points (75 m) so the edge is continuous. */
const SMOOTH_PTS = 3;
/** Beach ends whose landward normal turns more than this from the beach's mean are trimmed. */
const MAX_TURN_DEG = 40;

// metres per degree at the town's latitude (WGS84)
const phi = (LAT0 * Math.PI) / 180;
const M_LAT = 111132.92 - 559.82 * Math.cos(2 * phi) + 1.175 * Math.cos(4 * phi);
const M_LON = 111412.84 * Math.cos(phi) - 93.5 * Math.cos(3 * phi);
const toPyr = (lon, lat) => { const [x, y] = lonlatToPx(lon, lat, 0); return [x + ORIGIN[0], y + ORIGIN[1]]; };

async function fetchCache() {
  const body = new URLSearchParams({ data: fs.readFileSync(QUERY5, "utf8") });
  for (let attempt = 0; attempt < 6; attempt++) {
    for (const ep of ENDPOINTS) {
      try {
        const r = await fetch(ep, { method: "POST", body, headers: { "User-Agent": "itaverso-pipeline" } });
        const text = await r.text();
        if (r.ok && text.includes('"elements"')) { fs.writeFileSync(CACHE5, text); return; }
        console.warn(`${ep}: HTTP ${r.status}`);
      } catch (e) { console.warn(`${ep}: ${e.message}`); }
    }
    await new Promise((res) => setTimeout(res, 15000 * 2 ** attempt));
  }
  throw new Error("Overpass is busy; try again later");
}

/** Mainland coastline ways (lon/lat arrays), land on the left of their direction (OSM rule). */
function coastWays() {
  const out = [];
  for (const e of JSON.parse(fs.readFileSync(CACHE1, "utf8")).elements) {
    if (e.type !== "way" || e.tags?.natural !== "coastline" || !e.geometry) continue;
    if (e.nodes[0] === e.nodes[e.nodes.length - 1]) continue; // islets
    out.push(e.geometry.map((g) => [g.lon, g.lat]));
  }
  return out;
}

/** Resample a lon/lat polyline every `step` metres of ground: [{lon, lat, s}] (s = arc length). */
function resample(ll, step) {
  const m = ll.map(([lon, lat]) => [lon * M_LON, lat * M_LAT]);
  const out = [];
  let carry = 0, s = 0;
  for (let k = 0; k + 1 < m.length; k++) {
    const [ax, ay] = m[k], [bx, by] = m[k + 1];
    const L = Math.hypot(bx - ax, by - ay);
    for (let t = carry; t < L; t += step) out.push({ e: ax + ((bx - ax) * t) / L, n: ay + ((by - ay) * t) / L, s: s + t });
    carry = (carry - L) % step;
    if (carry < 0) carry += step;
    s += L;
  }
  const [lx, ly] = m[m.length - 1];
  out.push({ e: lx, n: ly, s });
  return out.map((p) => ({ lon: p.e / M_LON, lat: p.n / M_LAT, e: p.e, n: p.n, s: p.s }));
}

// ---------------- obstacles in pyramid px, with a coarse grid index ----------------
const G = 256;
class Index {
  constructor() { this.cells = new Map(); }
  add(item, x0, y0, x1, y1) {
    for (let gy = Math.floor(y0 / G); gy <= Math.floor(y1 / G); gy++)
      for (let gx = Math.floor(x0 / G); gx <= Math.floor(x1 / G); gx++) {
        const k = gx * 100000 + gy;
        if (!this.cells.has(k)) this.cells.set(k, []);
        this.cells.get(k).push(item);
      }
  }
  at(x, y) { return this.cells.get(Math.floor(x / G) * 100000 + Math.floor(y / G)) || []; }
}

function inRing(x, y, ring) {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i], [xj, yj] = ring[j];
    if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
function segDist(x, y, ax, ay, bx, by) {
  const dx = bx - ax, dy = by - ay, L2 = dx * dx + dy * dy || 1;
  const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / L2));
  return Math.hypot(x - ax - t * dx, y - ay - t * dy);
}

function loadObstacles() {
  const roads = new Index(), solids = new Index(), beaches = new Index();
  for (const ln of JSON.parse(fs.readFileSync(ROADS, "utf8")).lines_px) {
    const r = ln.half_width_px;
    const pts = ln.pts.map(([x, y]) => [x + ORIGIN[0], y + ORIGIN[1]]);
    for (let k = 0; k + 1 < pts.length; k++) {
      const [ax, ay] = pts[k], [bx, by] = pts[k + 1];
      roads.add([ax, ay, bx, by, r], Math.min(ax, bx) - r, Math.min(ay, by) - r, Math.max(ax, bx) + r, Math.max(ay, by) + r);
    }
  }
  const ring = (geom) => geom.map((g) => toPyr(g.lon, g.lat));
  const addPoly = (idx, rings) => {
    const xs = rings[0].map((p) => p[0]), ys = rings[0].map((p) => p[1]);
    idx.add(rings, Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys));
  };
  let nb = 0, ns = 0;
  for (const e of JSON.parse(fs.readFileSync(CACHE5, "utf8")).elements) {
    const t = e.tags || {};
    if (e.type === "way" && e.geometry?.length > 2) {
      const r = ring(e.geometry);
      if (t.natural === "beach") { addPoly(beaches, [r]); nb++; }
      else if (t.building || t.man_made) {
        // piers and groynes are lines: give them a few metres of width as a thin ring
        const closed = e.nodes[0] === e.nodes[e.nodes.length - 1];
        if (closed) addPoly(solids, [r]);
        else for (let k = 0; k + 1 < r.length; k++) {
          const [ax, ay] = r[k], [bx, by] = r[k + 1];
          roads.add([ax, ay, bx, by, 8], Math.min(ax, bx) - 8, Math.min(ay, by) - 8, Math.max(ax, bx) + 8, Math.max(ay, by) + 8);
        }
        ns++;
      }
    } else if (e.type === "relation" && t.natural === "beach") {
      // outer rings only; a beach's holes (rare) are still beach for this purpose
      for (const m of e.members || []) if (m.role === "outer" && m.geometry?.length > 2) { addPoly(beaches, [ring(m.geometry)]); nb++; }
    }
  }
  return { roads, solids, beaches, nb, ns };
}

const hitRoad = (idx, x, y) => idx.at(x, y).some(([ax, ay, bx, by, r]) => segDist(x, y, ax, ay, bx, by) <= r);
const hitPoly = (idx, x, y) => idx.at(x, y).some((rings) => inRing(x, y, rings[0]));

/** How far (pyramid px, + seaward) the stitched beach waterline (beach.mjs) is from the OSM point. */
export function beachShift(x, y) {
  const l = beachLine(x - ORIGIN[0]);
  if (!l) return 0;
  const dy = l.y + ORIGIN[1] - y;
  // a point round a headland is not on this beach; tapered so neighbours never step apart
  return dy * l.w * Math.max(0, Math.min(1, (340 - Math.abs(dy)) / 100));
}

// Smooth shoreline alignment (metres along the landward normal: negative = seaward, positive = landward)
// for the eastern coast where beachLine() is inactive (cols -1..+38), matching the baked beach edge.
const EAST_SHORE_SHIFT_M = [
  [-1.0, -4], [0.0, -24], [0.3, -34], [1.0, -34], [2.0, -24], [3.0, -32], [3.4, -36],
  [4.0, -22], [5.5, -17], [7.0, -18], [8.0, -11], [9.5, -18], [10.3, -24], [11.5, -6],
  [12.5, -2], [15.0, 0], [17.0, 8], [18.5, 4], [20.5, 10], [22.5, 4], [23.3, 0],
  [24.5, 30], [26.5, 28], [28.5, 36], [30.0, 38], [31.5, 22], [33.0, 5],
  [34.0, 16], [34.9, 0], [36.5, 15], [38.0, 0],
];
const smooth01 = (v) => (v <= 0 ? 0 : v >= 1 ? 1 : v * v * (3 - 2 * v));

/** Deterministic smooth normal shift (m) along the eastern beach where beachLine() is null. */
export function eastShoreShiftM(col) {
  if (col <= EAST_SHORE_SHIFT_M[0][0] || col >= EAST_SHORE_SHIFT_M[EAST_SHORE_SHIFT_M.length - 1][0]) {
    return 0;
  }
  let q = 0;
  while (q + 1 < EAST_SHORE_SHIFT_M.length - 1 && col > EAST_SHORE_SHIFT_M[q + 1][0]) q++;
  const [c0, v0] = EAST_SHORE_SHIFT_M[q], [c1, v1] = EAST_SHORE_SHIFT_M[q + 1];
  const t = smooth01((col - c0) / (c1 - c0));
  return v0 + (v1 - v0) * t;
}

/** Pyramid px per metre of ground from lon/lat towards ground direction (de, dn) (unit). */
function pxPerMetre(p, de, dn) {
  const a = toPyr(p.lon, p.lat);
  const b = toPyr(p.lon + (10 * de) / M_LON, p.lat + (10 * dn) / M_LAT);
  return [(b[0] - a[0]) / 10, (b[1] - a[1]) / 10];
}

export function build() {
  const ob = loadObstacles();
  const lines = [];
  const inRect = ([x, y]) => x >= RECT[0] && x <= RECT[2] && y >= RECT[1] && y <= RECT[3];
  for (const way of coastWays()) {
    const pts = resample(way, STEP_M / 5); // fine samples for the obstacle search
    // landward normal in ground metres: left of the direction (smoothed over +-2 samples)
    const pt = pts.map((p, k) => {
      const a = pts[Math.max(0, k - 5)], b = pts[Math.min(pts.length - 1, k + 5)];
      const L = Math.hypot(b.e - a.e, b.n - a.n) || 1;
      const de = -(b.n - a.n) / L, dn = (b.e - a.e) / L;
      const n = pxPerMetre(p, de, dn);
      const xy = toPyr(p.lon, p.lat);
      let sand = MAX_M;
      for (let s = 0; s <= MAX_M; s += RAY_STEP_M) {
        const x = xy[0] + n[0] * s, y = xy[1] + n[1] * s;
        if (hitRoad(ob.roads, x, y) || hitPoly(ob.solids, x, y)) { sand = s; break; }
      }
      const beach = BEACH_PROBE_M.some((s) => hitPoly(ob.beaches, xy[0] + n[0] * s, xy[1] + n[1] * s));
      const clamp = Math.max(0, Math.min(CLAMP_MAX_M, sand * CLAMP_FRAC, sand - CLAMP_MARGIN_M));
      return { ...p, xy, n, sand, clamp, beach: beach && clamp > 0 && inRect(xy) };
    });
    // runs of beach
    let run = [];
    const flush = () => {
      if (run.length && run[run.length - 1].s - run[0].s >= MIN_RUN_M) lines.push(run);
      run = [];
    };
    for (const p of pt) { if (p.beach) run.push(p); else flush(); }
    flush();
  }
  // a beach's ends can reach round a rocky point, where the line turns hard: trim them back to
  // where the land side still faces the way it does along the beach, so the strip never folds
  for (let i = lines.length - 1; i >= 0; i--) {
    const run = lines[i];
    let mx = 0, my = 0;
    for (const p of run) { const l = Math.hypot(...p.n); mx += p.n[0] / l; my += p.n[1] / l; }
    const ml = Math.hypot(mx, my);
    const ok = (p) => (p.n[0] * mx + p.n[1] * my) / (Math.hypot(...p.n) * ml) > Math.cos((MAX_TURN_DEG * Math.PI) / 180);
    let a = 0, b = run.length;
    while (a < b && !ok(run[a])) a++;
    while (b > a && !ok(run[b - 1])) b--;
    const kept = run.slice(a, b);
    if (kept.length && kept[kept.length - 1].s - kept[0].s >= MIN_RUN_M) lines[i] = kept;
    else lines.splice(i, 1);
  }
  // every STEP_M along each run; the clamp is the least of the fine samples around a point, so a
  // narrow obstacle between two output points is never jumped over by the interpolation
  const out = lines.map((run) => {
    const s0 = run[0].s, s1 = run[run.length - 1].s;
    const n = Math.max(2, Math.round((s1 - s0) / STEP_M) + 1);
    const res = [];
    for (let k = 0; k < n; k++) {
      const s = s0 + ((s1 - s0) * k) / (n - 1);
      let best = run[0];
      for (const p of run) if (Math.abs(p.s - s) < Math.abs(best.s - s)) best = p;
      const clamp = Math.min(...run.filter((p) => Math.abs(p.s - s) <= STEP_M).map((p) => p.clamp));
      const end = Math.min(1, (s - s0) / END_FADE_M, (s1 - s) / END_FADE_M);
      res.push({ x: best.xy[0], y: best.xy[1], nx: best.n[0], ny: best.n[1], clamp, end, sand: best.sand });
    }
    // smooth the clamp along the beach so the edge never steps between neighbours: erode it
    // (least over +-SMOOTH_PTS) and then blur it with a kernel no wider than that, so the result
    // is never above the raw clamp at any point
    const R = SMOOTH_PTS;
    const eroded = res.map((_, k) => Math.min(...res.slice(Math.max(0, k - R), k + R + 1).map((p) => p.clamp)));
    const w = Array.from({ length: 2 * R + 1 }, (_, j) => Math.exp(-(((j - R) / (R / 2)) ** 2) / 2));
    for (let k = 0; k < res.length; k++) {
      let a = 0, sw = 0;
      for (let j = -R; j <= R; j++) {
        const e = eroded[Math.min(res.length - 1, Math.max(0, k + j))];
        a += w[j + R] * e; sw += w[j + R];
      }
      res[k].clamp = Math.min(res[k].clamp, a / sw);
    }
    return res;
  });
  return { lines: out, stats: { beaches: ob.nb, solids: ob.ns } };
}

/**
 * The points moved onto the stitched waterline (#217) and eastern baked beach alignment. Where the
 * waterline moves landward of OSM's, that much less sand is in front of the first obstacle, so the
 * clamp shrinks safely (never below 0 and smoothed monotonically so adjacent steps stay <= 2 m).
 */
export function onBeachLine(lines) {
  return lines.map((l) => {
    const out = l.map((p) => {
      // the normal points landward (px per metre), so its share of dy is the sand lost or gained
      const dy = beachShift(p.x, p.y);
      let x = p.x, y = p.y, clamp = p.clamp;
      if (dy !== 0) {
        const gain = (dy * p.ny) / (p.nx * p.nx + p.ny * p.ny || 1);
        y += dy;
        if (gain > 0) clamp = Math.max(0, clamp - gain);
      } else {
        const sm = eastShoreShiftM((p.x - ORIGIN[0]) / CELL_PX);
        if (sm !== 0) {
          x += p.nx * sm;
          y += p.ny * sm;
          if (sm > 0) clamp = Math.max(0, clamp - sm);
        }
      }
      return {
        ...p,
        x: Math.max(RECT[0], Math.min(RECT[2], x)),
        y: Math.max(RECT[1], Math.min(RECT[3], y)),
        clamp,
      };
    });
    for (let k = 1; k < out.length; k++) out[k].clamp = Math.min(out[k].clamp, out[k - 1].clamp + 2.0);
    for (let k = out.length - 2; k >= 0; k--) out[k].clamp = Math.min(out[k].clamp, out[k + 1].clamp + 2.0);
    return out;
  });
}

/** The lines of an encoded shore file. */
export function decode(b) {
  let o = b.indexOf(0) + 1;
  const n = b.readUInt32LE(o), lines = []; o += 4;
  for (let i = 0; i < n; i++) {
    const m = b.readUInt32LE(o), l = []; o += 4;
    for (let k = 0; k < m; k++, o += 24) { const [x, y, nx, ny, clamp, end] = [0, 1, 2, 3, 4, 5].map((q) => b.readFloatLE(o + q * 4)); l.push({ x, y, nx, ny, clamp, end }); }
    lines.push(l);
  }
  return lines;
}

export function encode(lines) {
  const head = Buffer.from(
    "itaverso-shore 1\npipeline/build_shore.mjs from OSM coastline, natural=beach, roads and buildings (#61)\n" +
      "(c) OpenStreetMap contributors, ODbL 1.0\n\0",
    "utf8",
  );
  const n = lines.reduce((a, l) => a + l.length, 0);
  const b = Buffer.alloc(4 + lines.length * 4 + n * 24);
  let o = 0;
  b.writeUInt32LE(lines.length, o); o += 4;
  for (const l of lines) {
    b.writeUInt32LE(l.length, o); o += 4;
    for (const p of l) for (const v of [p.x, p.y, p.nx, p.ny, p.clamp, p.end]) { b.writeFloatLE(v, o); o += 4; }
  }
  return Buffer.concat([head, b]);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const realignIdx = process.argv.indexOf("--realign");
  let lines, stats = { beaches: "cached", solids: "cached" };
  if (realignIdx !== -1) {
    const rawPath = process.argv[realignIdx + 1];
    if (!rawPath) throw new Error("--realign requires a shore.bin path");
    lines = decode(fs.readFileSync(rawPath));
  } else {
    if (process.argv.includes("--fetch") || !fs.existsSync(CACHE5)) await fetchCache();
    ({ lines, stats } = build());
  }
  const aligned = onBeachLine(lines);
  const bin = encode(aligned);
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, bin);
  const pts = aligned.flat();
  const q = (a, f) => { const s = [...a].sort((x, y) => x - y); return s[Math.floor((s.length - 1) * f)]; };
  console.log(`${stats.beaches} beach areas, ${stats.solids} buildings/piers near the coast`);
  console.log(`${aligned.length} beaches, ${pts.length} points, ${bin.length} B -> ${path.relative(root, OUT)}`);
  for (const l of aligned) {
    const len = l.length * STEP_M;
    const sandPart = l[0]?.sand != null ? `  sand p10/p50 ${q(l.map((p) => p.sand), 0.1).toFixed(0)}/${q(l.map((p) => p.sand), 0.5).toFixed(0)} m` : "";
    console.log(`  x ${l[0].x.toFixed(0)}..${l[l.length - 1].x.toFixed(0)}  ${(len / 1000).toFixed(2)} km${sandPart}  clamp min/p50 ${Math.min(...l.map((p) => p.clamp)).toFixed(1)}/${q(l.map((p) => p.clamp), 0.5).toFixed(1)} m`);
  }
}
