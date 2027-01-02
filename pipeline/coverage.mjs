// Coverage tracker (#37): tiles/coverage.json and tiles/COVERAGE.md, rewritten from the
// cell states and the run records. Used by generate.mjs after every run and by qa.mjs
// after accept/reject marks (#38).
import fs from "node:fs";
import path from "node:path";
import { cellId } from "./grid.mjs";
import { googleSpend } from "./budget.mjs";

const round = (v, d = 4) => +Number(v).toFixed(d);

/** Rows of tiles/ledger.jsonl. */
export function readLedger(T) {
  const f = path.join(T, "ledger.jsonl");
  return fs.existsSync(f) ? fs.readFileSync(f, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)) : [];
}

/**
 * Manual re-rolls per `${cell}|${phase}`: `reroll` rows (written when a re-roll's render
 * starts) minus `reroll_released` rows (the run never produced a new tile for it). The
 * single source for the cap in generate.mjs, the tracker and the QA sheets.
 */
export function rerollCounts(rows) {
  const n = new Map();
  for (const r of rows) {
    if (r.kind !== "reroll" && r.kind !== "reroll_released") continue;
    const k = `${r.cell}|${r.phase}`;
    n.set(k, (n.get(k) || 0) + (r.kind === "reroll" ? 1 : -1));
  }
  return n;
}

/**
 * The manual re-roll cap for one cell and phase: `base` (3, ADR-003 section 5) plus any
 * owner-approved extra re-rolls in pipeline/reroll-approvals.json (`approvals` rows of
 * { cell, phase, extra }).
 */
export function loadRerollApprovals() {
  return JSON.parse(fs.readFileSync(new URL("./reroll-approvals.json", import.meta.url), "utf8")).approvals;
}

export function rerollMax(approvals, cell, phase, base = 3) {
  let n = base;
  for (const a of approvals || []) if (a.cell === cell && a.phase === phase) n += Math.max(0, Math.floor(Number(a.extra) || 0));
  return n;
}

/** Run records in tiles/runs/, oldest first. */
export function loadRuns(T) {
  const dir = path.join(T, "runs");
  return fs.existsSync(dir)
    ? fs.readdirSync(dir).filter((f) => f.endsWith(".json")).sort().map((f) => JSON.parse(fs.readFileSync(path.join(dir, f), "utf8")))
    : [];
}

export function writeCoverage({ T, state, cellsDef, order, runs }) {
  const byId = new Map(order.map((c) => [c.id, c]));
  const coveragePath = path.join(T, "coverage.json");
  const rr = rerollCounts(readLedger(T));
  for (const [id, s] of Object.entries(state.cells)) s.rerolls = rr.get(`${id}|${byId.get(id)?.phase}`) || 0;
  const areas = {};
  const tot = { cells: 0, done: 0, flagged: 0, pending: 0 };
  for (const a of cellsDef.areas) {
    const s = { name: a.name, phase: a.phase, issue: a.issue, total: a.cells.length, done: 0, flagged: 0, pending: 0 };
    for (const [i, j] of a.cells) {
      const st = state.cells[cellId(i, j)]?.status;
      if (st === "done") s.done++; else if (st === "flagged") s.flagged++; else s.pending++;
    }
    areas[a.key] = s;
    for (const k of Object.keys(tot)) tot[k] += k === "cells" ? s.total : s[k];
  }
  const cells = Object.values(state.cells);
  const qa = {
    accepted: cells.filter((c) => c.review?.mark === "accept").length,
    rejected: cells.filter((c) => c.review?.mark === "reject").length,
    unreviewedFlagged: cells.filter((c) => c.status === "flagged" && !c.review).length,
    rerolls: cells.reduce((s, c) => s + (c.rerolls || 0), 0),
  };
  const sum = (f) => runs.reduce((s, r) => s + (f(r) || 0), 0);
  const totals = {
    ...tot,
    runs: runs.length,
    xai_calls: sum((r) => r.xai?.calls), xai_images: sum((r) => r.xai?.images), xai_usd: round(sum((r) => r.xai?.cost_usd)),
    gemini_calls: sum((r) => r.gemini?.calls), gemini_images: sum((r) => r.gemini?.images), gemini_est_usd: round(sum((r) => r.gemini?.cost_usd)),
    google_requests: sum((r) => r.google?.requests), google_root_requests: sum((r) => r.google?.root_requests),
    // Google bills per root request (session); tile requests are $0 (billing report, #2/#17)
    // photo audits (#149) also fetch Map Tiles API 2D satellite tiles, estimated as budget.mjs does
    google_tile_requests: sum((r) => r.google?.requests), google_2d_tile_requests: sum((r) => r.google?.tiles_2d),
    google_est_usd: round(googleSpend(runs).usd),
  };
  const hasGemini = cells.some((c) => String(c.model || "").startsWith("gemini-"));
  const attribution = hasGemini
    ? "3D base data: Google. Image models: xAI Grok Imagine, Google Gemini."
    : "3D base data: Google. Image model: xAI Grok Imagine.";
  const cov = {
    updated: new Date().toISOString(), seed: cellsDef.seed,
    grid: "docs/grid.md (#4): 1024 px frame, 896 px step, 0.25 m/px",
    attribution,
    totals, qa, areas, cells: Object.fromEntries(Object.entries(state.cells).sort()),
  };
  fs.writeFileSync(coveragePath, JSON.stringify(cov, null, 1) + "\n");

  // Human summary with a small text map of Phase 2 (# done, ! flagged, . pending).
  const p2 = order.filter((c) => c.phase === 2);
  let minI = Infinity, maxI = -Infinity, minJ = Infinity, maxJ = -Infinity;
  for (let k = 0; k < p2.length; k++) {
    const ci = p2[k].i, cj = p2[k].j;
    if (ci < minI) minI = ci; if (ci > maxI) maxI = ci;
    if (cj < minJ) minJ = cj; if (cj > maxJ) maxJ = cj;
  }
  const rows = [];
  if (p2.length) {
    for (let j = minJ; j <= maxJ; j++) {
      let line = `${String(j).padStart(3)} `;
      for (let i = minI; i <= maxI; i++) {
        const c = byId.get(cellId(i, j));
        const st = state.cells[cellId(i, j)]?.status;
        line += !c || c.phase !== 2 ? "   " : st === "done" ? "  #" : st === "flagged" ? "  !" : "  .";
      }
      rows.push(line);
    }
  }
  const headerCols = p2.length
    ? Array.from({ length: maxI - minI + 1 }, (_, k) => String(minI + k).padStart(3)).join("")
    : "";
  const md = [
    "# Itaverso tile coverage", "",
    `Updated ${cov.updated}. Stylized tiles only; raw base renders are never stored (ADR-001).`, "",
    `**${tot.done + tot.flagged} of ${tot.cells} cells drawn, ${tot.pending} to go** (${tot.flagged} flagged for manual QA).`, "",
    "| Area | Issue | Phase | Cells | Done | Flagged | To go |", "|---|---|---|---|---|---|---|",
    ...Object.entries(areas).map(([k, a]) => `| ${a.name} (\`${k}\`) | #${a.issue} | ${a.phase} | ${a.total} | ${a.done} | ${a.flagged} | ${a.pending} |`),
    "", "## Spend so far (all runs, one record each in runs/)", "",
    "| Runs | xAI calls | xAI images | xAI $ (API cost field) | Google root requests | Google $ (est.) | Google tile requests ($0) |", "|---|---|---|---|---|---|---|",
    `| ${totals.runs} | ${totals.xai_calls} | ${totals.xai_images} | $${totals.xai_usd.toFixed(2)} | ${totals.google_root_requests} | $${totals.google_est_usd.toFixed(3)} | ${totals.google_tile_requests} |`,
    ...(totals.gemini_calls > 0 ? ["", `Gemini runs: ${totals.gemini_calls} calls, ${totals.gemini_images} images (~$${totals.gemini_est_usd.toFixed(2)} est. against Google AI credits).`] : []),
    "", "Google bills Photorealistic 3D Tiles per root request (one per session) at about $0.006; the renderer's tile requests are not billed (billing report, #2, #17).", "",
    "## Phase 2 map", "", "`#` done, `!` flagged, `.` to go. Columns are i (west to east), rows are j (inland to sea).", "",
    "```", `    ${headerCols}`, ...rows, "```", "",
    "## Manual QA (#38)", "",
    `${qa.accepted} accepted, ${qa.rejected} rejected, ${qa.unreviewedFlagged} flagged and not reviewed yet; ${qa.rerolls} manual re-rolls so far (at most 3 per cell per phase).`,
    "Contact sheets per area, flagged and rejected cells first: `qa/README.md`.", "",
    "## Stitched output and previews (stitch.mjs, #35)", "",
    "- `stitched/<area>/<cell>.webp`: seam-resolved 896 px cores, the canonical output (format: docs/stitched-tiles.md on main)",
    "- `stitched/index.json`: placement, sources, tone and seam numbers per cell",
    "- `phase2-preview.jpg`, `<area>/preview.jpg`: stitched previews at 1 m/px; `stitched/phase2-seams.jpg`: the same with seam paths in red", "",
    `Attribution: ${attribution}`, "",
  ].join("\n");
  fs.writeFileSync(path.join(T, "COVERAGE.md"), md);
}
