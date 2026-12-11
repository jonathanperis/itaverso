// Google 3D Tiles depth pass (#68, ADR-001 2026-12-08 amendment):
//
// Renders strictly derived elevation/depth rasters (z_up quantized 12-bit + valid mask B = 255;
// ZERO RGB/colour pixels stored, cached, or logged) using the exact orthographic camera of
// grid.mjs (#4) / base.mjs (#137).
//
//   node depth.mjs --plan     free: show planned cells and cumulative Google budget; no Google call
//   node depth.mjs            PAID (Google only, $0 xAI): run only via manual render-depth.yml dispatch
//   PIPELINE_MOCK=1 node depth.mjs   free self-test using mock.mjs synthetic height rasters
//
// Hard caps (clamped in code so env cannot raise them):
//   MAX_GOOGLE_REQUESTS      3D tile requests cap per run          (<= 60000)
//   BATCH_SIZE               cells per browser session / run        (<= 30)
//   GOOGLE_TASK_BUDGET_USD   cumulative budget over tiles/runs/*.json (<= 325)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { loadCells, buildOrder, areaKeys } from "./order.mjs";
import { BASE_GOOGLE_TOTAL, baseOrder, baseCamera, baseRect } from "./base.mjs";
import { SEA_IDS } from "./sea.mjs";
import { googlePrices, googleSpend, loadRunRecords } from "./budget.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");
const PLAN = process.argv.includes("--plan");

const num = (name, def, max) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
  return max === undefined ? v : Math.min(v, max);
};

const AREA = (process.env.AREA || "centro").trim();
const BASE = AREA === "base";
const ALL = AREA === "all";
const BATCH_SIZE = Math.max(1, Math.floor(num("BATCH_SIZE", 12, 30)));
const CELLS_INPUT = (process.env.CELLS || "").split(/[\s,]+/).filter(Boolean);
const MAX_GOOGLE_REQUESTS = Math.floor(num("MAX_GOOGLE_REQUESTS", 15000, 60000));
const MIN_REQUESTS_PER_CELL = Math.floor(num("MIN_REQUESTS_PER_CELL", 400));
const MAX_SSE = num("MAX_SSE", 8, 64);
const RUN_DEADLINE_MIN = num("RUN_DEADLINE_MIN", 90, 130);
const REBUILD = process.env.REBUILD === "1";
const PROCEDURAL_SEA = process.env.PROCEDURAL_SEA !== "0";

const PRICES = googlePrices();
const GOOGLE_TASK_BUDGET_USD = PRICES.budgetUsd;
const GOOGLE_USD_PER_ROOT = PRICES.perRoot;

const RUN_ID = process.env.GITHUB_RUN_ID
  ? `depth-${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}`
  : `depth-local-${Date.now()}`;
const RUN_URL = process.env.GITHUB_RUN_ID
  ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}`
  : null;

const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(repo, ".work"));
const T = path.join(TILES_DIR, "tiles");
const GOOGLE_KEY = process.env.GOOGLE_MAPS_API_KEY || "";
const mask = (s) => (GOOGLE_KEY ? String(s).split(GOOGLE_KEY).join("***") : String(s));
const log = (...a) => console.log(mask(a.join(" ")));
const round = (v, d = 4) => +Number(v).toFixed(d);

const cellsDef = loadCells();
const detailOrder = buildOrder(cellsDef);
const baseCells = baseOrder();
const allCandidates = BASE
  ? baseCells
  : ALL
    ? detailOrder
    : (() => {
      const ks = areaKeys(cellsDef, AREA);
      return detailOrder.filter((c) => ks.includes(c.area));
    })();
if (!BASE && !ALL && !allCandidates.length) {
  throw new Error(`unknown AREA "${AREA}" (use one of: all, base, phase2, populated, ${cellsDef.areas.map((a) => a.key).join(", ")})`);
}
const byId = new Map((BASE ? baseCells : detailOrder).map((c) => [c.id, c]));

const depthIndexPath = path.join(T, "depth", "index.json");
const bRect = baseRect(cellsDef);
const state = fs.existsSync(depthIndexPath)
  ? JSON.parse(fs.readFileSync(depthIndexPath, "utf8"))
  : {
    encoding: "rgba8-lossless-z12-g8", tile_px: 1024, core_px: 896, z_min_m: -32.0, z_step_m: 0.25,
    base_origin_canvas_px: [bRect.ox, bRect.oy], cells: {}, base: {},
  };
if (!state.base_origin_canvas_px) state.base_origin_canvas_px = [bRect.ox, bRect.oy];
if (!state.cells) state.cells = {};
if (!state.base) state.base = {};

const RUNS_DIR = path.join(T, "runs");
const pastRuns = loadRunRecords(RUNS_DIR, RUN_ID);
const pastSpend = googleSpend(pastRuns, PRICES);
const budgetLeft = GOOGLE_TASK_BUDGET_USD - pastSpend.usd >= GOOGLE_USD_PER_ROOT;
let runCap = budgetLeft ? MAX_GOOGLE_REQUESTS : 0;
if (BASE) {
  const baseUsed = pastRuns.filter((r) => r.area === "base" && r.kind === "depth").reduce((s, r) => s + (r.google?.requests || 0), 0);
  runCap = Math.min(runCap, Math.max(0, BASE_GOOGLE_TOTAL - baseUsed));
}

const storeMap = BASE ? state.base : state.cells;
const needsCell = (c) => REBUILD || !storeMap[c.id] || !fs.existsSync(path.join(T, storeMap[c.id].file));

let batch;
if (CELLS_INPUT.length) {
  batch = CELLS_INPUT.map((id) => {
    const c = byId.get(id);
    if (!c) throw new Error(`unknown cell ${id} for AREA=${AREA}`);
    return c;
  }).filter((c) => REBUILD || !storeMap[c.id]);
} else {
  batch = allCandidates.filter((c) => !(PROCEDURAL_SEA && !BASE && SEA_IDS.has(c.id))).filter(needsCell).slice(0, BATCH_SIZE);
}
if (batch.length > BATCH_SIZE) batch = batch.slice(0, BATCH_SIZE);

if (PLAN) {
  log(`depth plan (AREA=${AREA}): ${batch.length} queued of ${allCandidates.length} candidates (cap BATCH_SIZE=${BATCH_SIZE}, MAX_GOOGLE_REQUESTS=${runCap})`);
  log(`cumulative Google spend so far: $${pastSpend.usd.toFixed(3)} / $${GOOGLE_TASK_BUDGET_USD} (${pastSpend.runs} runs, ${pastSpend.roots} roots)`);
  if (batch.length) log(`next cells: ${batch.map((c) => c.id).join(" ")}`);
  process.exit(0);
}

if (!process.env.PIPELINE_MOCK && !GOOGLE_KEY) {
  throw new Error("GOOGLE_MAPS_API_KEY is required (or set PIPELINE_MOCK=1 for synthetic mock run)");
}
if (!budgetLeft) {
  throw new Error(`cumulative Google budget exhausted: $${pastSpend.usd.toFixed(3)} >= $${GOOGLE_TASK_BUDGET_USD}`);
}

const RAW_DEPTH = path.join(WORK_DIR, "depth-raw");
fs.mkdirSync(RAW_DEPTH, { recursive: true });
fs.mkdirSync(path.join(T, "depth"), { recursive: true });

const started = new Date().toISOString();
const outcome = { done: [], notRendered: [] };
let stopReason = null;
let renderer = null;

function saveRun(finished = null) {
  const g = renderer?.counts || { requests: 0, rootRequests: 0, aborted: 0 };
  const row = {
    run_id: RUN_ID, kind: "depth", url: RUN_URL, started, finished, area: AREA,
    batch: batch.map((c) => c.id), ...outcome, stop_reason: stopReason,
    xai: { calls: 0, images: 0, cost_usd: 0, cap: 0 },
    google: {
      requests: g.requests, root_requests: g.rootRequests, aborted: g.aborted, cap: runCap, max_sse: MAX_SSE,
      est_usd: round(g.rootRequests * GOOGLE_USD_PER_ROOT),
    },
  };
  fs.mkdirSync(RUNS_DIR, { recursive: true });
  fs.writeFileSync(path.join(RUNS_DIR, `${RUN_ID}.json`), mask(JSON.stringify(row, null, 1)) + "\n");
  return row;
}

try {
  if (batch.length > 0) {
    const { startDepthRenderer } = process.env.PIPELINE_MOCK === "1"
      ? await import("./mock.mjs")
      : { startDepthRenderer: (opts) => import("./render.mjs").then((m) => m.startRenderer({ ...opts, depth: true })) };
    renderer = await startDepthRenderer({ key: GOOGLE_KEY, maxSse: MAX_SSE, requestCap: runCap, log });
    const deadline = Date.now() + RUN_DEADLINE_MIN * 60000;
    for (const c of batch) {
      if (runCap - renderer.counts.requests < MIN_REQUESTS_PER_CELL) { stopReason = "Google request cap"; break; }
      if (Date.now() > deadline) { stopReason = "run deadline"; break; }
      const tmp = path.join(RAW_DEPTH, `${c.id}.webp`);
      let r;
      try {
        r = await renderer.render(c.i, c.j, tmp, BASE ? baseCamera(c.i, c.j) : undefined);
      } catch (e) {
        log(`${c.id}: depth render failed: ${mask(e?.message || e).slice(0, 300)}`);
        outcome.notRendered.push(c.id);
        stopReason = "render error";
        break;
      } finally {
        saveRun();
      }
      log(`${c.id} (${c.area}): depth render ${r.seconds}s, ${r.googleRequests} requests, err=${r.minGeometricErrorM}m, empty=${r.backgroundShare}${r.incomplete ? " INCOMPLETE" : ""}`);
      if (r.incomplete) {
        outcome.notRendered.push(c.id);
        if (r.overCap) { stopReason = "Google request cap"; break; }
        if (r.tilesFailed >= 3) { stopReason = `Google refused ${r.tilesFailed} tile request(s)`; break; }
        continue;
      }
      const rel = BASE ? `depth/base/${c.id}.webp` : `depth/${c.area}/${c.id}.webp`;
      const dst = path.join(T, rel);
      fs.mkdirSync(path.dirname(dst), { recursive: true });
      fs.renameSync(tmp, dst);
      storeMap[c.id] = {
        i: c.i, j: c.j, area: c.area, file: rel,
        google_requests: r.googleRequests, background_share: r.backgroundShare ?? null,
        run_id: RUN_ID, updated: new Date().toISOString(),
      };
      outcome.done.push(c.id);
    }
  }
} catch (e) {
  console.error(`FAILED: ${mask(e?.stack || e)}`);
  process.exitCode = 1;
} finally {
  if (renderer) await renderer.close();
  fs.rmSync(RAW_DEPTH, { recursive: true, force: true });
  state.updated = new Date().toISOString();
  state.cells = Object.fromEntries(Object.entries(state.cells).sort());
  state.base = Object.fromEntries(Object.entries(state.base).sort());
  fs.mkdirSync(path.dirname(depthIndexPath), { recursive: true });
  fs.writeFileSync(depthIndexPath, JSON.stringify(state, null, 1) + "\n");
  const runRow = saveRun(new Date().toISOString());
  const g = runRow.google;
  log(`depth summary (${RUN_ID}): done ${outcome.done.length}/${batch.length}, notRendered ${outcome.notRendered.length}, google ${g.root_requests} roots / ${g.requests} tiles ($${g.est_usd.toFixed(3)}), xai $0`);
}
