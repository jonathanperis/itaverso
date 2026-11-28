// Itaverso tile grid (#4) in JavaScript: a line-for-line port of
// tools/grid/itaverso_grid.py. docs/grid.md is the specification; test.mjs checks
// this file against its test vectors. Never use a per-cell lookAt (grid.md says why).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const P = JSON.parse(fs.readFileSync(path.join(here, "..", "tools", "grid", "params.json"), "utf8"));

const rad = (d) => (d * Math.PI) / 180;
export const LON0 = P.origin.lon, LAT0 = P.origin.lat, H0 = P.origin.h;
const HEADING = rad(P.camera.headingDeg);
const TILT = rad(-P.camera.pitchDeg);
export const MPP = P.tile.metresPerPx;
export const CELL_PX = P.tile.cellPx;
export const FRAME_PX = P.tile.framePx;
export const OVERLAP_PX = P.tile.overlapPx;
export const FEATHER_PX = P.tile.featherPx;

const A = 6378137.0, F = 1 / 298.257223563, E2 = F * (2 - F);

export function geodeticToEcef(lon, lat, h) {
  const lo = rad(lon), la = rad(lat);
  const n = A / Math.sqrt(1 - E2 * Math.sin(la) ** 2);
  return [(n + h) * Math.cos(la) * Math.cos(lo), (n + h) * Math.cos(la) * Math.sin(lo), (n * (1 - E2) + h) * Math.sin(la)];
}

const O = geodeticToEcef(LON0, LAT0, H0);
const sl = Math.sin(rad(LAT0)), cl = Math.cos(rad(LAT0)), so = Math.sin(rad(LON0)), co = Math.cos(rad(LON0));
// rows: unit vectors east, north, up in ECEF
const ENU_AXES = [[-so, co, 0], [-sl * co, -sl * so, cl], [cl * co, cl * so, sl]];
const sh = Math.sin(HEADING), ch = Math.cos(HEADING), st = Math.sin(TILT), ct = Math.cos(TILT);
export const RIGHT = [ch, -sh, 0];
export const UP = [sh * st, ch * st, ct];
export const DIR = [sh * ct, ch * ct, -st];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

export function ecefToEnu(p) {
  const d = [p[0] - O[0], p[1] - O[1], p[2] - O[2]];
  return ENU_AXES.map((ax) => dot(ax, d));
}
export const enuVecToEcef = (v) => [0, 1, 2].map((k) => v[0] * ENU_AXES[0][k] + v[1] * ENU_AXES[1][k] + v[2] * ENU_AXES[2][k]);
export const enuToEcef = (e) => enuVecToEcef(e).map((x, k) => x + O[k]);

export function lonlatToImage(lon, lat, h = 0) {
  const enu = ecefToEnu(geodeticToEcef(lon, lat, h));
  return [dot(enu, RIGHT), dot(enu, UP), dot(enu, DIR)];
}
export function lonlatToPx(lon, lat, h = 0) {
  const [x, y] = lonlatToImage(lon, lat, h);
  return [x / MPP, -y / MPP];
}
export const pxToCell = (px, py) => [Math.floor(px / CELL_PX + 0.5), Math.floor(py / CELL_PX + 0.5)];

/**
 * Grid camera centred on canvas px (px, py) with an orthographic frustum `frustumWidthM`
 * wide. Same orientation everywhere; only the position (and, for the base layer #137, the
 * frustum) changes.
 */
export function cameraAtPx(px, py, frustumWidthM = FRAME_PX * MPP, backM = 3000) {
  const X = px * MPP, Y = -py * MPP;
  const enu = [0, 1, 2].map((k) => X * RIGHT[k] + Y * UP[k] - backM * DIR[k]);
  return { position: enuToEcef(enu), direction: enuVecToEcef(DIR), up: enuVecToEcef(UP), frustumWidthM };
}
/** Camera for the frame of cell (i, j). Same orientation for every cell; only the position moves. */
export function cellCamera(i, j, backM = 3000) {
  return cameraAtPx(i * CELL_PX, j * CELL_PX, FRAME_PX * MPP, backM);
}

/** Cell id used in file names and the tracker: x<i>_y<j>, e.g. x-2_y1. */
export const cellId = (i, j) => `x${i}_y${j}`;
export function parseCellId(id) {
  const m = /^x(-?\d+)_y(-?\d+)$/.exec(id);
  if (!m) throw new Error(`bad cell id ${id}`);
  return [Number(m[1]), Number(m[2])];
}
