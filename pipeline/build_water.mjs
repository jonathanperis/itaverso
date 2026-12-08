// The OSM land/water mask for the viewer's ship layer (#57): crates/viewer/data/water.bin.
//
// From OpenStreetMap only (no Google, no xAI, no drawn pixels), matching pipeline/osmwater.mjs:
//  - coast: OSM natural=coastline ways and closed islet rings (tools/grid/cache/overpass1.json),
//    projected to canvas px (docs/grid.md). Starting from open sea below the map (sea = true),
//    a ray straight down (+y) toggles sea at each crossing, so an even number of crossings is sea.
//  - river: OSM river and estuary polygons (pipeline/river.json rings_px), even-odd point-in-polygon.
//
// Output (little-endian), embedded by crates/viewer/src/ships.rs:
//   text header ending in "\n\0": magic "itaverso-water 1", the source and the ODbL credit
//   u32 coast polyline count; per polyline: u32 point count, then count x (f32 x, f32 y) canvas px
//   u32 river ring count; per ring: u32 point count, then count x (f32 x, f32 y) canvas px
//
//   node pipeline/build_water.mjs
//
// Data (c) OpenStreetMap contributors, ODbL 1.0.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { lonlatToPx } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.join(here, "..");
const CACHE1 = path.join(root, "tools", "grid", "cache", "overpass1.json");
const RIVER = path.join(here, "river.json");
const OUT = path.join(root, "crates", "viewer", "data", "water.bin");

export function loadSource() {
  const op1 = JSON.parse(fs.readFileSync(CACHE1, "utf8"));
  const coast = [];
  for (const e of op1.elements) {
    if (e.type !== "way" || e.tags?.natural !== "coastline" || !e.geometry || e.geometry.length < 2) continue;
    coast.push(e.geometry.map((g) => lonlatToPx(g.lon, g.lat, 0)));
  }
  const riv = JSON.parse(fs.readFileSync(RIVER, "utf8"));
  const river = (riv.rings_px || []).filter((r) => r.length >= 4);
  return { coast, river };
}

function encodePolylines(polys) {
  const n = polys.reduce((a, p) => a + p.length, 0);
  const b = Buffer.alloc(4 + polys.length * 4 + n * 8);
  let o = 0;
  b.writeUInt32LE(polys.length, o); o += 4;
  for (const p of polys) {
    b.writeUInt32LE(p.length, o); o += 4;
    for (const [x, y] of p) {
      b.writeFloatLE(x, o); o += 4;
      b.writeFloatLE(y, o); o += 4;
    }
  }
  return b;
}

export function encode(coast, river) {
  const head = Buffer.from(
    "itaverso-water 1\npipeline/build_water.mjs from OSM coastline and river polygons (#57)\n" +
      "(c) OpenStreetMap contributors, ODbL 1.0\n\0",
    "utf8",
  );
  return Buffer.concat([head, encodePolylines(coast), encodePolylines(river)]);
}

function readPolylines(b, o) {
  const n = b.readUInt32LE(o); o += 4;
  const polys = [];
  for (let i = 0; i < n; i++) {
    const m = b.readUInt32LE(o); o += 4;
    const pts = [];
    for (let k = 0; k < m; k++, o += 8) {
      pts.push([b.readFloatLE(o), b.readFloatLE(o + 4)]);
    }
    polys.push(pts);
  }
  return [polys, o];
}

export function decode(b) {
  const nul = b.indexOf(0);
  if (nul < 0) throw new Error("missing header terminator");
  let o = nul + 1;
  const [coast, o1] = readPolylines(b, o);
  const [river] = readPolylines(b, o1);
  return { coast, river };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const { coast, river } = loadSource();
  const bin = encode(coast, river);
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, bin);
  const cPts = coast.reduce((a, p) => a + p.length, 0);
  const rPts = river.reduce((a, p) => a + p.length, 0);
  console.log(`${coast.length} coastline ways (${cPts} pts), ${river.length} river rings (${rPts} pts), ${bin.length} B -> ${path.relative(root, OUT)}`);
}
