// Low-zoom base layer (#137): one picture under the whole coverage rectangle, so the map
// has no paper holes where no detailed cell is planned.
//
// The base grid is the detail grid scaled by STEP = 8: one base cell covers 8 x 8 detail
// cells, its frame is 1024 px with a 896 px core and a 128 px overlap, exactly like a
// detail frame. So one base px is 8 canvas px (2 m of image plane, the pyramid's z 5),
// and the same seam stitcher places base frames on a "base canvas" in base px.
//
//  - base cell (I, J), I >= 0, J >= 0, counted from the top-left of the rectangle
//    (the pyramid origin, docs/grid.md): its core covers canvas px
//    x in [OX + 7168 I, OX + 7168 (I + 1)), y in [OY + 7168 J, OY + 7168 (J + 1));
//  - base px (u, v) of the base canvas (frame/core coordinates as in stitch.mjs, with
//    (I, J) in place of (i, j)) maps to canvas px X = OX + 8 (u + 448), Y = OY + 8 (v + 448);
//  - camera: the grid camera (#4) centred on the core, orthographic frustum 2048 m wide.
// Raw renders stay transient (ADR-001) exactly like detail frames: generate.mjs with
// AREA=base renders, stylizes and stores only the stylized frames in tiles/base/.
import { CELL_PX, FRAME_PX, MPP, cameraAtPx } from "./grid.mjs";
import { loadCells } from "./order.mjs";

export const BASE_STEP = 8; // detail cells per base cell, each way
export const BASE_MPP = MPP * BASE_STEP; // 2 m per px of image plane (z 5)
export const BASE_SPAN_PX = BASE_STEP * CELL_PX; // 7168 canvas px per base core
export const BASE_XAI_TOTAL = 110; // hard cap on xAI images for the whole layer, all runs together (owner: 50 -> 110 on 2026-11-28 to redraw the inland frames)
export const BASE_GEMINI_TOTAL = 80; // hard cap on Gemini NB3 base repairs + 2K upscales across all runs (#260)
export const BASE_GOOGLE_TOTAL = 60000; // hard cap on Google tile requests for the whole layer

/** The coverage rectangle in cells (bounding box of cells.json, all phases) and its canvas origin. */
export function baseRect(cells = loadCells()) {
  const all = cells.areas.flatMap((a) => a.cells);
  const i0 = Math.min(...all.map((c) => c[0])), i1 = Math.max(...all.map((c) => c[0]));
  const j0 = Math.min(...all.map((c) => c[1])), j1 = Math.max(...all.map((c) => c[1]));
  const ox = i0 * CELL_PX - CELL_PX / 2, oy = j0 * CELL_PX - CELL_PX / 2;
  return { i0, i1, j0, j1, ox, oy, cols: Math.ceil((i1 - i0 + 1) / BASE_STEP), rows: Math.ceil((j1 - j0 + 1) / BASE_STEP) };
}

export const baseId = (I, J) => `b${I}_${J}`;
export function parseBaseId(id) {
  const m = /^b(\d+)_(\d+)$/.exec(id);
  if (!m) throw new Error(`bad base cell id ${id}`);
  return [Number(m[1]), Number(m[2])];
}

/** Canvas px rectangle [x0, x1) x [y0, y1) of the core of base cell (I, J). */
export function baseCoreCanvas(I, J, r = baseRect()) {
  const x0 = r.ox + I * BASE_SPAN_PX, y0 = r.oy + J * BASE_SPAN_PX;
  return { x0, y0, x1: x0 + BASE_SPAN_PX, y1: y0 + BASE_SPAN_PX };
}

/** Grid camera of base cell (I, J): centred on its core, frustum 1024 base px = 2048 m. */
export function baseCamera(I, J, r = baseRect()) {
  const c = baseCoreCanvas(I, J, r);
  return cameraAtPx((c.x0 + c.x1) / 2, (c.y0 + c.y1) / 2, FRAME_PX * BASE_MPP);
}

/**
 * Base cells in tile order: breadth-first from the base cell that holds the seed (0, 0),
 * like order.mjs, so every frame after the first has drawn neighbours to tone-match to.
 * Shaped like order.mjs entries: { id, i: I, j: J, area: "base", phase: "base", dist, rank }.
 */
export function baseOrder(r = baseRect()) {
  const si = Math.floor((0 - r.i0) / BASE_STEP), sj = Math.floor((0 - r.j0) / BASE_STEP);
  const out = [];
  for (let J = 0; J < r.rows; J++) for (let I = 0; I < r.cols; I++) {
    out.push({ id: baseId(I, J), i: I, j: J, area: "base", phase: "base", issue: 137, dist: Math.abs(I - si) + Math.abs(J - sj) });
  }
  out.sort((a, b) => a.dist - b.dist || Math.abs(a.j - sj) - Math.abs(b.j - sj) || a.i - b.i || a.j - b.j);
  out.forEach((c, k) => { c.rank = k; });
  return out;
}
