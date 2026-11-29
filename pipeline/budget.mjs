// Google spend across all paid runs (generate.mjs and photo-audit.mjs, #149), from the run
// records in tiles/runs/*.json. One rule for every job that calls Google, so the
// cumulative cap (GOOGLE_TASK_BUDGET_USD, at most $325) holds over all of them.
//
// Estimate, per run record:
//   Photorealistic 3D Tiles: root requests x GOOGLE_USD_PER_ROOT (one root per browser
//     session; the renderer's tile requests are $0 on the billing report, #2/#17);
//   Map Tiles API 2D Tiles (satellite, photo audit only): google.tiles_2d x
//     GOOGLE_USD_PER_2D_TILE. List price $0.60 per 1,000 after 100,000 free a month
//     (SKU "Map Tiles API: 2D Map Tiles", checked 2026-11-28); the estimate ignores the free
//     tier, so it is a worst case. Session token requests are not billed.
import fs from "node:fs";
import path from "node:path";

export const BUDGET_MAX_USD = 325; // owner: $150 -> $300 -> $325 on 2026-11-28 (trial credit ~US$330, no auto top-up)
export const DEFAULT_USD_PER_ROOT = 0.006;
export const DEFAULT_USD_PER_2D_TILE = 0.0006;

const num = (name, def, max) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
  return max === undefined ? v : Math.min(v, max);
};

/** Prices and the cumulative cap from env (the cap is clamped to BUDGET_MAX_USD). */
export function googlePrices() {
  return {
    budgetUsd: num("GOOGLE_TASK_BUDGET_USD", BUDGET_MAX_USD, BUDGET_MAX_USD),
    perRoot: num("GOOGLE_USD_PER_ROOT", DEFAULT_USD_PER_ROOT),
    per2dTile: num("GOOGLE_USD_PER_2D_TILE", DEFAULT_USD_PER_2D_TILE),
  };
}

/** Run records in `runsDir`, oldest first, without the one named `excludeId`. */
export function loadRunRecords(runsDir, excludeId = null) {
  if (!fs.existsSync(runsDir)) return [];
  return fs.readdirSync(runsDir).filter((f) => f.endsWith(".json") && f !== `${excludeId}.json`).sort()
    .map((f) => JSON.parse(fs.readFileSync(path.join(runsDir, f), "utf8")));
}

/** Estimated Google spend of one run record. */
export const runGoogleUsd = (r, p = googlePrices()) =>
  (r.google?.root_requests || 0) * p.perRoot + (r.google?.tiles_2d || 0) * p.per2dTile;

/** Totals over run records: roots, 3D tile requests, 2D tiles and the estimate. */
export function googleSpend(runs, p = googlePrices()) {
  const s = { runs: runs.length, roots: 0, tiles: 0, tiles2d: 0, usd: 0 };
  for (const r of runs) {
    s.roots += r.google?.root_requests || 0;
    s.tiles += r.google?.requests || 0;
    s.tiles2d += r.google?.tiles_2d || 0;
    s.usd += runGoogleUsd(r, p);
  }
  return s;
}
