// Procedural open sea (procedural-sea-v1) for cells whose whole core lies offshore
// (pipeline/sea.json, from the OSM coastline). On such frames the image model either
// returned the style reference tile or invented land (#46), so these cells are drawn
// here instead: no Google render and no xAI call. Everything is a function of canvas
// pixel coordinates, so neighbouring sea cells line up exactly; the seam step then
// tone-matches them to the model-drawn cells next to them.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { CELL_PX, FRAME_PX } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
export const SEA = JSON.parse(fs.readFileSync(path.join(here, "sea.json"), "utf8"));
export const SEA_IDS = new Set(SEA.cells.map((c) => c.id));
export const SEA_MODEL = "procedural-sea-v1";

const W = FRAME_PX;
// Palette from the stylized tiles (art-direction.md, sampled from model-drawn sea):
// distance offshore in canvas px -> RGB.
const STOPS = [[0, [80, 176, 160]], [260, [46, 168, 186]], [700, [18, 148, 172]], [1300, [6, 124, 154]], [2400, [2, 108, 144]]];
const FOAM = [246, 248, 240];

function coastPy(px) {
  const { x0_px, step_px, py } = SEA.coast;
  const t = (px - x0_px) / step_px;
  const k = Math.max(0, Math.min(py.length - 2, Math.floor(t)));
  const f = Math.max(0, Math.min(1, t - k));
  return py[k] * (1 - f) + py[k + 1] * f;
}

// deterministic value noise on canvas coordinates
function hash(x, y) {
  let h = (x * 374761393 + y * 668265263) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}
function noise(x, y, s) {
  const gx = Math.floor(x / s), gy = Math.floor(y / s), fx = x / s - gx, fy = y / s - gy;
  const u = fx * fx * (3 - 2 * fx), v = fy * fy * (3 - 2 * fy);
  const a = hash(gx, gy), b = hash(gx + 1, gy), c = hash(gx, gy + 1), d = hash(gx + 1, gy + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
function palette(d) {
  for (let k = 1; k < STOPS.length; k++) {
    if (d <= STOPS[k][0]) {
      const [d0, c0] = STOPS[k - 1], [d1, c1] = STOPS[k];
      const t = Math.max(0, (d - d0) / (d1 - d0));
      return c0.map((v, i) => v + (c1[i] - v) * t);
    }
  }
  return STOPS.at(-1)[1];
}

/** Raw RGB (1024 x 1024 x 3) of the frame of sea cell (i, j). */
export function drawSea(i, j) {
  const out = Buffer.alloc(W * W * 3);
  const ox = i * CELL_PX - W / 2, oy = j * CELL_PX - W / 2;
  const coast = new Float64Array(W);
  for (let x = 0; x < W; x++) coast[x] = coastPy(ox + x);
  for (let y = 0; y < W; y++) {
    for (let x = 0; x < W; x++) {
      const X = ox + x, Y = oy + y;
      const d = Math.max(0, Y - coast[x]); // px offshore, down the screen
      const col = palette(d + 60 * (noise(X, Y, 420) - 0.5));
      // swell crests roughly parallel to the coast, spacing growing offshore
      const spacing = 150 + Math.min(d, 2400) * 0.05;
      const wob = 34 * Math.sin(X / 230 + 2.2 * noise(X, Y, 340)) + 22 * (noise(X, Y, 110) - 0.5);
      const phase = (d + wob) / spacing;
      const f = phase - Math.floor(phase);
      const fade = Math.max(0.2, 1 - d / 2800);
      const strength = fade * (0.35 + 0.9 * noise(X, Y, 160));
      // crest: a bright foam line, then white water trailing behind it as speckled froth
      const crestW = 0.025 + 0.03 * noise(X, Y, 60);
      let foam = f < crestW ? (1 - f / crestW) : 0;
      const trail = 0.22 * fade;
      if (f >= crestW && f < crestW + trail) {
        const t = (f - crestW) / trail;
        foam = Math.max(foam, (1 - t) * (noise(X, Y, 5) > 0.45 + 0.4 * t ? 0.85 : 0.15));
      }
      foam *= Math.min(1, strength);
      // wave face just ahead of the crest: slightly lighter water
      const face = f > 0.8 ? ((f - 0.8) / 0.2) * 0.12 * fade : 0;
      const spark = noise(X, Y, 7) > 0.95 ? 0.3 * fade : 0;
      const k = (y * W + x) * 3;
      for (let c = 0; c < 3; c++) {
        let v = col[c] + (255 - col[c]) * face + 4 * (noise(X, Y, 40) - 0.5);
        v = v + (FOAM[c] - v) * Math.min(1, foam + spark);
        out[k + c] = Math.max(0, Math.min(255, Math.round(v)));
      }
    }
  }
  return out;
}
