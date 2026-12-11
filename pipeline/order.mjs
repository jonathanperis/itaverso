// Deterministic tile order (ADR-003 section 3): breadth-first over the 4-neighbours of
// all covered cells, starting at the seed (0, 0), sorted by (bfs distance, |j|, i).
// The order is a pure function of the grid, so re-runs and resumed runs agree.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { cellId } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));

export function loadCells() {
  return JSON.parse(fs.readFileSync(path.join(here, "cells.json"), "utf8"));
}

export function buildOrder(cells) {
  const info = new Map();
  for (const a of cells.areas) for (const [i, j] of a.cells) info.set(cellId(i, j), { i, j, area: a.key, issue: a.issue, phase: a.phase });
  const [si, sj] = cells.seed;
  const dist = new Map([[cellId(si, sj), 0]]);
  const queue = [[si, sj]];
  while (queue.length) {
    const [i, j] = queue.shift();
    const d = dist.get(cellId(i, j));
    for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
      const id = cellId(i + di, j + dj);
      if (info.has(id) && !dist.has(id)) { dist.set(id, d + 1); queue.push([i + di, j + dj]); }
    }
  }
  const out = [];
  for (const [id, c] of info) {
    // Cells cut off from the seed (islands) go last, by grid distance.
    const d = dist.has(id) ? dist.get(id) : 1000 + Math.abs(c.i - si) + Math.abs(c.j - sj);
    out.push({ id, ...c, dist: d });
  }
  out.sort((a, b) => a.dist - b.dist || Math.abs(a.j) - Math.abs(b.j) || a.i - b.i || a.j - b.j);
  out.forEach((c, k) => { c.rank = k; });
  return out;
}

export const POPULATED_AREAS = ["centro", "sonhos-boca", "inner-ring", "south-strip"];

/** Areas an input selects: one area key, "phase2" (#46+#47), or "populated" (Phase 7 Tier 2). */
export function areaKeys(cells, sel) {
  if (sel === "phase2") return cells.areas.filter((a) => a.phase === 2).map((a) => a.key);
  if (sel === "populated") return POPULATED_AREAS.filter((k) => cells.areas.some((a) => a.key === k));
  if (!cells.areas.some((a) => a.key === sel)) throw new Error(`unknown area ${sel}`);
  return [sel];
}
