// Beach area polygons for the viewer's beach-life simulation (#67):
// crates/viewer/data/beach_areas.bin.
//
// From OpenStreetMap only (no Google, no xAI, no drawn pixels):
//  - OSM natural=beach ways and multipolygon relations (tools/grid/cache/overpass5.json, from
//    tools/grid/query5.overpassql), projected to z-8 pyramid px, clipped to the map rectangle
//    [0..94976, 0..19712], checked against planned cells in pipeline/cells.json, and simplified
//    to 2 px (0.5 m) tolerance.
//
// Output (little-endian), embedded by crates/viewer/src/beach_life.rs:
//   text header ending in "\n\0": magic "itaverso-beaches 1", source, ODbL credit
//   u32 polygon count; per polygon (west-to-east):
//     u16 name byte len, UTF-8 name bytes
//     4 x f32 bbox (min_x, min_y, max_x, max_y), f32 area_px2
//     u32 outer point count M, M x (f32 x, f32 y)
//     u32 hole count H, per hole: u32 hm, hm x (f32 x, f32 y)
//
//   node pipeline/build_beaches.mjs           # from the cache
//   node pipeline/build_beaches.mjs --fetch   # download overpass5.json again (Overpass, free)
//
// The raw overpass5.json cache is not committed; beach_areas.bin is.
// Data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CELL_PX, lonlatToPx } from "./grid.mjs";
import { ORIGIN, RECT } from "./build_shore.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "..");
const CACHE5 = path.join(root, "tools", "grid", "cache", "overpass5.json");
const QUERY5 = path.join(root, "tools", "grid", "query5.overpassql");
const CELLS = path.join(here, "cells.json");
const OUT = path.join(root, "crates", "viewer", "data", "beach_areas.bin");
const ENDPOINTS = [
  "https://overpass-api.de/api/interpreter",
  "https://z.overpass-api.de/api/interpreter",
  "https://overpass.private.coffee/api/interpreter",
];

/** Douglas-Peucker simplification tolerance in pyramid px (2 px = 0.5 m). */
export const TOL_PX = 2.0;
/** Minimum polygon area in pyramid px^2 (~62.5 m^2) to keep after clipping. */
const MIN_AREA_PX2 = 1000.0;

const toPyr = (lon, lat) => {
  const [x, y] = lonlatToPx(lon, lat, 0);
  return [x + ORIGIN[0], y + ORIGIN[1]];
};

async function fetchCache() {
  const body = new URLSearchParams({ data: fs.readFileSync(QUERY5, "utf8") });
  for (let attempt = 0; attempt < 6; attempt++) {
    for (const ep of ENDPOINTS) {
      try {
        const r = await fetch(ep, { method: "POST", body, headers: { "User-Agent": "itaverso-pipeline" } });
        const text = await r.text();
        if (r.ok && text.includes('"elements"')) {
          fs.mkdirSync(path.dirname(CACHE5), { recursive: true });
          fs.writeFileSync(CACHE5, text);
          return;
        }
        console.warn(`${ep}: HTTP ${r.status}`);
      } catch (e) {
        console.warn(`${ep}: ${e.message}`);
      }
    }
    await new Promise((res) => setTimeout(res, 15000 * 2 ** attempt));
  }
  throw new Error("Overpass is busy; try again later");
}

/** Join open OSM way point lists end-to-end into closed rings. */
export function joinWays(ways) {
  const segs = ways.filter((w) => w.length >= 2).map((w) => [...w]);
  const same = (a, b) => a[0] === b[0] && a[1] === b[1];
  const rings = [];
  while (segs.length) {
    let cur = segs.shift();
    let changed = true;
    while (!same(cur[0], cur[cur.length - 1]) && changed) {
      changed = false;
      for (let k = 0; k < segs.length; k++) {
        const w = segs[k];
        if (same(w[0], cur[cur.length - 1])) cur = cur.concat(w.slice(1));
        else if (same(w[w.length - 1], cur[cur.length - 1])) cur = cur.concat(w.slice(0, -1).reverse());
        else if (same(w[w.length - 1], cur[0])) cur = w.slice(0, -1).concat(cur);
        else if (same(w[0], cur[0])) cur = w.slice(1).reverse().concat(cur);
        else continue;
        segs.splice(k, 1);
        changed = true;
        break;
      }
    }
    if (same(cur[0], cur[cur.length - 1]) && cur.length >= 4) rings.push(cur);
  }
  return rings;
}

/** Sutherland-Hodgman polygon clip against axis-aligned rectangle `[x0, y0, x1, y1]`. */
export function clipRect(pts, rect = RECT) {
  const [x0, y0, x1, y1] = rect;
  const open =
    pts.length > 1 && pts[0][0] === pts[pts.length - 1][0] && pts[0][1] === pts[pts.length - 1][1]
      ? pts.slice(0, -1)
      : [...pts];
  const edges = [
    [(p) => p[0] >= x0, (a, b) => [x0, a[1] + ((b[1] - a[1]) * (x0 - a[0])) / (b[0] - a[0] || 1e-9)]],
    [(p) => p[0] <= x1, (a, b) => [x1, a[1] + ((b[1] - a[1]) * (x1 - a[0])) / (b[0] - a[0] || 1e-9)]],
    [(p) => p[1] >= y0, (a, b) => [a[0] + ((b[0] - a[0]) * (y0 - a[1])) / (b[1] - a[1] || 1e-9), y0]],
    [(p) => p[1] <= y1, (a, b) => [a[0] + ((b[0] - a[0]) * (y1 - a[1])) / (b[1] - a[1] || 1e-9), y1]],
  ];
  let out = open;
  for (const [inside, intersect] of edges) {
    if (!out.length) return [];
    const inp = out;
    out = [];
    let s = inp[inp.length - 1];
    for (const e of inp) {
      if (inside(e)) {
        if (!inside(s)) out.push(intersect(s, e));
        out.push(e);
      } else if (inside(s)) {
        out.push(intersect(s, e));
      }
      s = e;
    }
  }
  return out;
}

/** Douglas-Peucker simplification on an open-vertex closed polygon ring. */
export function simplifyClosed(pts, tol = TOL_PX) {
  if (pts.length < 4) return pts;
  const ring = [...pts, pts[0]];
  const rdp = (a, b) => {
    const [x1, y1] = ring[a];
    const [x2, y2] = ring[b];
    const dx = x2 - x1;
    const dy = y2 - y1;
    const n = Math.hypot(dx, dy) || 1e-9;
    let best = 0;
    let idx = -1;
    for (let k = a + 1; k < b; k++) {
      const [x0, y0] = ring[k];
      const d = Math.abs(dy * x0 - dx * y0 + x2 * y1 - y2 * x1) / n;
      if (d > best) {
        best = d;
        idx = k;
      }
    }
    if (idx < 0 || best <= tol) return [ring[a]];
    return rdp(a, idx).concat(rdp(idx, b));
  };
  const [x0, y0] = ring[0];
  let mid = 0;
  let far = -1;
  for (let k = 0; k < ring.length; k++) {
    const d2 = (ring[k][0] - x0) ** 2 + (ring[k][1] - y0) ** 2;
    if (d2 > far) {
      far = d2;
      mid = k;
    }
  }
  const raw = rdp(0, mid).concat(rdp(mid, ring.length - 1));
  const out = [];
  for (const p of raw) {
    if (!out.length || Math.hypot(p[0] - out[out.length - 1][0], p[1] - out[out.length - 1][1]) > 0.5) {
      out.push(p);
    }
  }
  if (out.length > 1 && Math.hypot(out[0][0] - out[out.length - 1][0], out[0][1] - out[out.length - 1][1]) <= 0.5) {
    out.pop();
  }
  return out;
}

export function ringArea(pts) {
  let a = 0;
  for (let i = 0, j = pts.length - 1; i < pts.length; j = i++) {
    a += pts[j][0] * pts[i][1] - pts[i][0] * pts[j][1];
  }
  return Math.abs(a) / 2;
}

function ringBbox(pts) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const [x, y] of pts) {
    if (x < minX) minX = x;
    if (y < minY) minY = y;
    if (x > maxX) maxX = x;
    if (y > maxY) maxY = y;
  }
  return [minX, minY, maxX, maxY];
}

function loadPlannedCells() {
  const cells = JSON.parse(fs.readFileSync(CELLS, "utf8"));
  const set = new Set();
  for (const a of cells.areas) for (const [i, j] of a.cells) set.add(`${i},${j}`);
  for (const extra of cells.added || []) for (const [i, j] of extra.cells) set.add(`${i},${j}`);
  return set;
}

function touchesPlannedCell(bbox, planned) {
  const [x0, y0, x1, y1] = bbox;
  const cx0 = Math.floor((x0 - ORIGIN[0]) / CELL_PX + 0.5);
  const cx1 = Math.floor((x1 - ORIGIN[0]) / CELL_PX + 0.5);
  const cy0 = Math.floor((y0 - ORIGIN[1]) / CELL_PX + 0.5);
  const cy1 = Math.floor((y1 - ORIGIN[1]) / CELL_PX + 0.5);
  for (let j = cy0; j <= cy1; j++) {
    for (let i = cx0; i <= cx1; i++) {
      if (planned.has(`${i},${j}`)) return true;
    }
  }
  return false;
}

export function build() {
  const data = JSON.parse(fs.readFileSync(CACHE5, "utf8"));
  const planned = loadPlannedCells();
  const beaches = [];
  for (const e of data.elements) {
    const t = e.tags || {};
    if (t.natural !== "beach") continue;
    const name = t.name || "";
    let outers = [];
    let inners = [];
    if (e.type === "way" && e.geometry?.length > 2) {
      outers = [e.geometry.map((g) => toPyr(g.lon, g.lat))];
    } else if (e.type === "relation") {
      const toPts = (g) => g.map((p) => [p.lon, p.lat]);
      const oWays = (e.members || []).filter((m) => m.role === "outer" && m.geometry?.length > 1).map((m) => toPts(m.geometry));
      const iWays = (e.members || []).filter((m) => m.role === "inner" && m.geometry?.length > 1).map((m) => toPts(m.geometry));
      outers = joinWays(oWays).map((r) => r.map(([lon, lat]) => toPyr(lon, lat)));
      inners = joinWays(iWays).map((r) => r.map(([lon, lat]) => toPyr(lon, lat)));
    }
    const clippedHoles = inners
      .map((r) => simplifyClosed(clipRect(r)))
      .filter((r) => r.length >= 3 && ringArea(r) >= MIN_AREA_PX2);
    for (const raw of outers) {
      const clipped = clipRect(raw);
      if (clipped.length < 3) continue;
      const outer = simplifyClosed(clipped);
      if (outer.length < 3) continue;
      const area = ringArea(outer);
      if (area < MIN_AREA_PX2) continue;
      const bbox = ringBbox(outer);
      if (!touchesPlannedCell(bbox, planned)) continue;
      const holes = clippedHoles.filter((h) => {
        const hb = ringBbox(h);
        return hb[2] >= bbox[0] && hb[0] <= bbox[2] && hb[3] >= bbox[1] && hb[1] <= bbox[3];
      });
      beaches.push({ name, bbox, area, outer, holes });
    }
  }
  beaches.sort((a, b) => a.bbox[0] - b.bbox[0] || a.bbox[1] - b.bbox[1]);
  return beaches;
}

export function encode(beaches) {
  const head = Buffer.from(
    "itaverso-beaches 1\npipeline/build_beaches.mjs from OSM natural=beach (#67)\n" +
      "(c) OpenStreetMap contributors, ODbL 1.0\n\0",
    "utf8",
  );
  const chunks = [head];
  const u32 = (n) => {
    const b = Buffer.allocUnsafe(4);
    b.writeUInt32LE(n, 0);
    return b;
  };
  const u16 = (n) => {
    const b = Buffer.allocUnsafe(2);
    b.writeUInt16LE(n, 0);
    return b;
  };
  chunks.push(u32(beaches.length));
  for (const b of beaches) {
    const nameBuf = Buffer.from(b.name || "", "utf8");
    chunks.push(u16(nameBuf.length), nameBuf);
    const hdr = Buffer.allocUnsafe(24);
    hdr.writeFloatLE(b.bbox[0], 0);
    hdr.writeFloatLE(b.bbox[1], 4);
    hdr.writeFloatLE(b.bbox[2], 8);
    hdr.writeFloatLE(b.bbox[3], 12);
    hdr.writeFloatLE(b.area, 16);
    hdr.writeUInt32LE(b.outer.length, 20);
    chunks.push(hdr);
    const pts = Buffer.allocUnsafe(b.outer.length * 8);
    for (let i = 0; i < b.outer.length; i++) {
      pts.writeFloatLE(b.outer[i][0], i * 8);
      pts.writeFloatLE(b.outer[i][1], i * 8 + 4);
    }
    chunks.push(pts, u32(b.holes?.length ?? 0));
    for (const h of b.holes || []) {
      chunks.push(u32(h.length));
      const hp = Buffer.allocUnsafe(h.length * 8);
      for (let i = 0; i < h.length; i++) {
        hp.writeFloatLE(h[i][0], i * 8);
        hp.writeFloatLE(h[i][1], i * 8 + 4);
      }
      chunks.push(hp);
    }
  }
  return Buffer.concat(chunks);
}

export function decode(buf) {
  const z = buf.indexOf(0);
  if (z < 0 || !buf.subarray(0, z).toString("utf8").startsWith("itaverso-beaches 1\n")) {
    throw new Error("bad beach_areas header");
  }
  let o = z + 1;
  const n = buf.readUInt32LE(o);
  o += 4;
  const beaches = [];
  for (let i = 0; i < n; i++) {
    const nameLen = buf.readUInt16LE(o);
    o += 2;
    const name = buf.subarray(o, o + nameLen).toString("utf8");
    o += nameLen;
    const bbox = [buf.readFloatLE(o), buf.readFloatLE(o + 4), buf.readFloatLE(o + 8), buf.readFloatLE(o + 12)];
    const area = buf.readFloatLE(o + 16);
    const m = buf.readUInt32LE(o + 20);
    o += 24;
    const outer = [];
    for (let k = 0; k < m; k++, o += 8) outer.push([buf.readFloatLE(o), buf.readFloatLE(o + 4)]);
    const hc = buf.readUInt32LE(o);
    o += 4;
    const holes = [];
    for (let h = 0; h < hc; h++) {
      const hm = buf.readUInt32LE(o);
      o += 4;
      const hole = [];
      for (let k = 0; k < hm; k++, o += 8) hole.push([buf.readFloatLE(o), buf.readFloatLE(o + 4)]);
      holes.push(hole);
    }
    beaches.push({ name, bbox, area, outer, holes });
  }
  if (o !== buf.length) throw new Error(`trailing bytes in beach_areas.bin: ${buf.length - o}`);
  return beaches;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.includes("--fetch") || !fs.existsSync(CACHE5)) await fetchCache();
  const beaches = build();
  const bin = encode(beaches);
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, bin);
  const verts = beaches.reduce((s, b) => s + b.outer.length, 0);
  console.log(`${beaches.length} beach areas, ${verts} vertices, ${bin.length} B -> ${path.relative(root, OUT)}`);
  for (const b of beaches) {
    console.log(
      `  ${(b.name || "(unnamed)").padEnd(16)} x ${b.bbox[0].toFixed(0)}..${b.bbox[2].toFixed(0)}  ` +
        `y ${b.bbox[1].toFixed(0)}..${b.bbox[3].toFixed(0)}  pts=${b.outer.length}  area=${(b.area / 16).toFixed(0)} m^2`,
    );
  }
}
