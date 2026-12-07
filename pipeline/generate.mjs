// Tile generation job runner (#34): base render (#33) -> xAI stylization -> in-job
// checks with retries -> v0 tone match (#35) -> stylized tiles, ledger and coverage
// tracker (#37) in TILES_DIR (a checkout of the `tiles` branch). The seam-resolved
// canonical output and the previews are built afterwards by stitch.mjs (#35).
//
//   node generate.mjs --plan     free: print the next batch and the caps; no paid calls
//   node generate.mjs            PAID: Google tiles + xAI. Run only from the
//                                generate-tiles workflow (manual dispatch).
//
// Hard caps (enforced here, clamped so env cannot raise them):
//   MAX_XAI_IMAGES        xAI image calls per run, every HTTP attempt counts  (<= 40)
//   MAX_GOOGLE_REQUESTS   tile.googleapis.com requests per run, a runaway guard (<= 15000)
//   GOOGLE_TASK_BUDGET_USD cumulative Google estimate over all runs logged in
//                         tiles/runs/*.json                                     (<= 325)
// Google bills Photorealistic 3D Tiles per root request (one per browser session); the
// renderer's tile requests are $0. Owner checked the billing report on 2026-11-28:
// SKU "Map Tiles API: Photorealistic 3D Tiles", 8 count, R$0.00 for a day with 9k+ tile
// requests over ~8 sessions (#2, #17). So the estimate is root requests x
// GOOGLE_USD_PER_ROOT (a conservative list price); tile requests are logged for information.
//   RUN_DEADLINE_MIN      stop starting new renders after this many minutes, so
//                         the job ends well inside its timeout                (<= 40)
//   ATTEMPTS_PER_CELL     xAI attempts per cell in this run (1 + retries)      (<= 3)
//   manual re-rolls       a cell named in CELLS that already has a tile is a manual
//                         re-roll; at most 3 per cell per phase (ADR-003 section 5),
//                         counted from `reroll` rows in the ledger; past that the cell
//                         is skipped. Every new candidate is kept in <area>/history/.
// Spend is written to disk as it happens (ledger line per xAI call, run record after
// every render and call), so a killed job still leaves a correct record.
// Raw renders go to WORK_DIR/raw only. The workflow deletes WORK_DIR in an always-run
// step. Nothing derived from raw pixels is written except numeric check scores.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { FRAME_PX, CELL_PX, cellId } from "./grid.mjs";
import { loadCells, buildOrder, areaKeys } from "./order.mjs";
import { toneMatch, overlapMad, neighbourContext } from "./seams.mjs";
import { checkFrame, thresholds } from "./checks.mjs";
import { SEA_IDS, SEA_MODEL, drawSea } from "./sea.mjs";
import { RIVER_IDS } from "./river.mjs";
import { osmMaskRegion } from "./osmwater.mjs";
import { writeCoverage, readLedger, rerollCounts, rerollMax, loadRerollApprovals } from "./coverage.mjs";
import { BASE_XAI_TOTAL, BASE_GOOGLE_TOTAL, baseOrder, baseId, baseCamera } from "./base.mjs";
import { googlePrices, googleSpend, loadRunRecords } from "./budget.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");
const PLAN = process.argv.includes("--plan");

// ---------- configuration and caps ----------
const num = (name, def, max) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
  return max === undefined ? v : Math.min(v, max);
};
const AREA = process.env.AREA || "centro";
// AREA=base (#137): the low-zoom base layer, 42 frames of 8 x 8 cells each (base.mjs),
// stored in tiles/base/ with their own index; at most BASE_XAI_TOTAL xAI images and
// BASE_GOOGLE_TOTAL Google tile requests for the whole layer, over all runs.
const BASE = AREA === "base";
const BATCH_SIZE = Math.floor(num("BATCH_SIZE", 6, 30));
const CELLS_INPUT = (process.env.CELLS || "").split(/[\s,]+/).filter(Boolean);
// The base layer has its own prompt family: a detail prompt (the workflow's default tile-v1) is
// swapped for tile-base-v1, so dispatching area=base with the defaults does the right thing.
const PROMPT_VERSION = (() => {
  const v = process.env.PROMPT_VERSION || "tile-v1";
  return BASE && !v.startsWith("tile-base") ? "tile-base-v1" : v;
})();
let MAX_XAI_IMAGES = Math.floor(num("MAX_XAI_IMAGES", 40, 40));
const MAX_GOOGLE_REQUESTS = Math.floor(num("MAX_GOOGLE_REQUESTS", 15000, 15000));
// cumulative cap and prices: budget.mjs, shared with the photo audit (#149)
const PRICES = googlePrices();
const GOOGLE_TASK_BUDGET_USD = PRICES.budgetUsd, GOOGLE_USD_PER_ROOT = PRICES.perRoot;
const MIN_REQUESTS_PER_CELL = Math.floor(num("MIN_REQUESTS_PER_CELL", 600));
const MAX_SSE = num("MAX_SSE", 8, 64);
const CONCURRENCY = Math.max(1, Math.floor(num("CONCURRENCY", 3, 4)));
const RUN_DEADLINE_MIN = num("RUN_DEADLINE_MIN", 30, 40);
// Open-sea cells (pipeline/sea.json) are drawn procedurally: no render, no xAI call.
const PROCEDURAL_SEA = process.env.PROCEDURAL_SEA !== "0";
// 1 + up to 2 automatic retries (ADR-003 section 5). Base frames get 2: the retry is what lets a
// reference_copy failure switch to the tile-base-v1-noref fallback, and it only runs on a failed
// check, so 42 frames still fit the layer's 50-image total (BASE_XAI_TOTAL caps it regardless).
const ATTEMPTS_PER_CELL = BASE ? 2 : Math.max(1, Math.floor(num("ATTEMPTS_PER_CELL", 3, 3)));
const MAX_MANUAL_REROLLS = 3; // per cell per phase (ADR-003 section 5)
// owner-approved extra re-rolls past that cap, per cell and phase (pipeline/reroll-approvals.json)
const REROLL_APPROVALS = loadRerollApprovals();
const maxRerolls = (c) => rerollMax(REROLL_APPROVALS, c.id, c.phase, MAX_MANUAL_REROLLS);
let XAI_BASE = process.env.XAI_BASE_URL || "https://api.x.ai/v1";
let GEMINI_BASE = process.env.GEMINI_BASE_URL || "https://generativelanguage.googleapis.com";
const TICKS_PER_USD = 1e10; // xAI usage.cost_in_usd_ticks
const XAI_EST_USD = 0.08; // used only when the API does not return a cost
const GEMINI_EST_USD = 0.04; // nominal 1K image estimate when billed to Gemini API credits
const ZDR = process.env.XAI_ZDR_CONFIRMED === "true";
// Re-runs keep GITHUB_RUN_ID, so the attempt number is part of the id: every attempt
// gets its own run record and none overwrites an earlier one.
const RUN_ID = process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}` : `local-${Date.now()}`;
const RUN_URL = process.env.GITHUB_RUN_ID
  ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}` : null;
const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(repo, ".work"));
const T = path.join(TILES_DIR, "tiles");

const XAI_KEY = process.env.XAI_API_KEY || "";
const GEMINI_KEY = process.env.GEMINI_API_KEY || "";
const GOOGLE_KEY = process.env.GOOGLE_MAPS_API_KEY || "";
const mask = (s) => [XAI_KEY, GEMINI_KEY, GOOGLE_KEY].filter(Boolean).reduce((t, k) => t.split(k).join("***"), String(s));
const log = (...a) => console.log(mask(a.join(" ")));
const round = (v, d = 4) => +Number(v).toFixed(d);

// ---------- prompt and reference ----------
// A prompt version: text, model settings and (optionally) the style reference, whose
// SHA-256 is checked. `fallback` names the version used for the retries of a frame whose
// output turned out to be a copy of the reference (open-sea frames do this, #46).
function loadPrompt(version) {
  const meta = JSON.parse(fs.readFileSync(path.join(here, "prompts", `${version}.json`), "utf8"));
  const text = fs.readFileSync(path.join(here, "prompts", meta.prompt), "utf8").trim();
  const P = { version, meta, text, sha: crypto.createHash("sha256").update(text).digest("hex"), refSha: null, refBuf: null };
  if (meta.reference) {
    P.refBuf = fs.readFileSync(path.join(repo, meta.reference.path));
    P.refSha = crypto.createHash("sha256").update(P.refBuf).digest("hex");
    if (P.refSha !== meta.reference.sha256) throw new Error(`${version}: reference SHA-256 mismatch: ${P.refSha}`);
    P.refUrl = `data:image/png;base64,${P.refBuf.toString("base64")}`;
  }
  return P;
}
const PRIMARY = loadPrompt(PROMPT_VERSION);
const FALLBACK = PRIMARY.meta.fallback ? loadPrompt(PRIMARY.meta.fallback) : null;
// Cells that touch the river or estuary (river.json) use the river prompt when one is set
// (owner decision 2026-11-28: fresh water is a darker, greener teal than the sea).
const RIVER_PROMPT_VERSION = (process.env.RIVER_PROMPT_VERSION || "").trim();
const RIVER_P = RIVER_PROMPT_VERSION ? loadPrompt(RIVER_PROMPT_VERSION) : null;
const RIVER_FB = RIVER_P?.meta.fallback ? loadPrompt(RIVER_P.meta.fallback) : null;
const promptMeta = PRIMARY.meta, promptSha = PRIMARY.sha, refSha = PRIMARY.refSha;
const providerOf = (P) => P.meta.provider || (String(P.meta.model || "").startsWith("gemini-") ? "gemini" : "xai");
const PROVIDER = providerOf(PRIMARY);
for (const p of [FALLBACK, RIVER_P, RIVER_FB].filter(Boolean)) {
  if (providerOf(p) !== PROVIDER) throw new Error(`${p.version}: provider ${providerOf(p)} != primary provider ${PROVIDER}`);
}
let MAX_IMAGES = PROVIDER === "gemini" ? Math.floor(num("MAX_GEMINI_IMAGES", MAX_XAI_IMAGES, 40)) : MAX_XAI_IMAGES;
// Quota pause (owner rule, 2026-11-28): the xAI subscription quota is shared by everything on
// the account; at 95% used, xAI generation pauses until the weekly reset. Mock runs and
// independent Gemini prompts are exempt.
{
  const until = Date.parse(process.env.XAI_PAUSED_UNTIL || "");
  if (PROVIDER === "xai" && process.env.PIPELINE_MOCK !== "1" && Number.isFinite(until) && Date.now() < until) {
    console.log(`xAI generation is paused until ${new Date(until).toISOString()} (XAI_PAUSED_UNTIL): no xAI call is made.`);
    process.exit(0);
  }
}

// ---------- state on the tiles branch ----------
const cellsDef = loadCells();
const detailOrder = buildOrder(cellsDef);
const order = BASE ? baseOrder() : detailOrder;
const byId = new Map(order.map((c) => [c.id, c]));
const coveragePath = path.join(T, "coverage.json");
const coverageState = fs.existsSync(coveragePath) ? JSON.parse(fs.readFileSync(coveragePath, "utf8")) : { cells: {} };
// the base layer keeps its own state next to its frames; coverage.json stays the detail tracker
const basePath = path.join(T, "base", "index.json");
const state = !BASE ? coverageState : fs.existsSync(basePath) ? JSON.parse(fs.readFileSync(basePath, "utf8")) : { cells: {} };
const RUNS_DIR = path.join(T, "runs");
const pastRuns = loadRunRecords(RUNS_DIR, RUN_ID);
// every Google run so far, photo-audit runs (2D satellite tiles too) included
const pastSpend = googleSpend(pastRuns, PRICES);
const pastGoogleTiles = pastSpend.tiles, pastGoogleRoots = pastSpend.roots, pastGoogleEst = pastSpend.usd;
// one session (root request) per run; stop if even that would cross the budget
const budgetLeft = GOOGLE_TASK_BUDGET_USD - pastGoogleEst >= GOOGLE_USD_PER_ROOT;
let runCap = budgetLeft ? MAX_GOOGLE_REQUESTS : 0;
if (BASE) {
  // whole-layer caps, counted from the ledger (calls) and the run records (Google)
  const usedProvider = readLedger(T).filter((r) => r.kind === "call" && r.area === "base").length;
  const usedGoogle = pastRuns.filter((r) => r.area === "base").reduce((a, r) => a + (r.google?.requests || 0), 0);
  MAX_IMAGES = Math.max(0, Math.min(MAX_IMAGES, BASE_XAI_TOTAL - usedProvider));
  runCap = Math.max(0, Math.min(runCap, BASE_GOOGLE_TOTAL - usedGoogle));
  log(`Base layer: ${usedProvider} of ${BASE_XAI_TOTAL} image calls and ${usedGoogle} of ${BASE_GOOGLE_TOTAL} Google tile requests used so far`);
}

// ---------- choose the batch ----------
const keys = BASE ? ["base"] : areaKeys(cellsDef, AREA);
let batch;
// manual re-rolls so far, per cell and phase, from the ledger
const rerollCount = rerollCounts(readLedger(T));
const isReroll = (c) => CELLS_INPUT.length > 0 && Boolean(state.cells[c.id]?.file);
if (CELLS_INPUT.length) {
  for (const id of CELLS_INPUT) if (!byId.has(id)) throw new Error(`unknown cell ${id}`);
  batch = order.filter((c) => CELLS_INPUT.includes(c.id)).filter((c) => {
    const n = rerollCount.get(`${c.id}|${c.phase}`) || 0;
    if (isReroll(c) && n >= maxRerolls(c)) { log(`${c.id}: skipped, already ${n} manual re-rolls in phase ${c.phase} (max ${maxRerolls(c)})`); return false; }
    return true;
  }).slice(0, BATCH_SIZE);
} else {
  batch = order.filter((c) => keys.includes(c.area) && !["done", "flagged"].includes(state.cells[c.id]?.status)).slice(0, BATCH_SIZE);
}
log(`Prompt ${PROMPT_VERSION} (sha256 ${promptSha.slice(0, 12)}), reference ${refSha ? refSha.slice(0, 12) : "none"}, ` +
  `fallback ${FALLBACK ? FALLBACK.version : "none"}, provider ${PROVIDER}, model ${promptMeta.model}, ZDR confirmed: ${ZDR}`);
log(`River prompt: ${RIVER_P ? `${RIVER_PROMPT_VERSION} for ${batch.filter((c) => RIVER_IDS.has(c.id)).map((c) => c.id).join(" ") || "no cell of this batch"}` : "off"}`);
log(`Area ${AREA} -> ${keys.join(", ")}; batch (${batch.length}/${BATCH_SIZE}): ${batch.map((c) => c.id).join(" ") || "(none)"}`);
log(`Manual re-rolls in this batch: ${batch.filter(isReroll).map((c) => `${c.id} (#${(rerollCount.get(`${c.id}|${c.phase}`) || 0) + 1} of ${maxRerolls(c)})`).join(" ") || "none"}; ${ATTEMPTS_PER_CELL} attempt(s) per cell`);
log(`Caps: ${MAX_IMAGES} ${PROVIDER} images, ${runCap} Google tile requests this run (runaway guard); Google so far ` +
  `${pastGoogleRoots} root requests = $${pastGoogleEst.toFixed(3)} est. of $${GOOGLE_TASK_BUDGET_USD} (${pastGoogleTiles} tile requests, $0); SSE ${MAX_SSE}, concurrency ${CONCURRENCY}`);
if (PLAN) process.exit(0);
if (!batch.length) { log("Nothing to do: every cell of this area is done or flagged."); process.exit(0); }
if (runCap < MIN_REQUESTS_PER_CELL) { log("Google task budget reached; not rendering. Needs an owner decision."); process.exit(1); }
const MOCK = process.env.PIPELINE_MOCK === "1";
const PROVIDER_KEY = PROVIDER === "gemini" ? GEMINI_KEY : XAI_KEY;
if (!MOCK && (!PROVIDER_KEY || !GOOGLE_KEY)) {
  console.error(`${PROVIDER === "gemini" ? "GEMINI_API_KEY" : "XAI_API_KEY"} and GOOGLE_MAPS_API_KEY are required`);
  process.exit(1);
}

// ---------- run ----------
const RAW = path.join(WORK_DIR, "raw");
fs.mkdirSync(RAW, { recursive: true });
fs.mkdirSync(T, { recursive: true });
const started = new Date().toISOString();
const ledgerPath = path.join(T, "ledger.jsonl");
let ledgerLines = 0;
// kind "call": one line per xAI request, written as soon as it returns (cost, ids, timing);
// kind "checks": scores of that candidate; kind "selected": which candidate became the tile.
const ledgerAppend = (row) => { fs.appendFileSync(ledgerPath, mask(JSON.stringify(row)) + "\n"); ledgerLines++; };
// A manual re-roll counts against the per-phase limit when its render starts (paid work
// begins); if the run then produces no new tile for it, a `reroll_released` row gives the
// slot back. The cell's review mark is only cleared when a new tile is finalized
// (finalizeCell), so a re-roll that produces nothing leaves an earlier accept in place.
const rerollStarted = new Set();
function startReroll(c) {
  if (!isReroll(c) || rerollStarted.has(c.id)) return;
  rerollStarted.add(c.id);
  const n = (rerollCount.get(`${c.id}|${c.phase}`) || 0) + 1;
  ledgerAppend({ kind: "reroll", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, phase: c.phase, n,
    max: maxRerolls(c), prompt_version: PROMPT_VERSION, attempts_per_cell: ATTEMPTS_PER_CELL, previous: state.cells[c.id].file,
    previous_prompt_version: state.cells[c.id].prompt_version, previous_run_id: state.cells[c.id].run_id });
}
const xai = { calls: 0, images: 0, costUsd: 0 };
const gemini = { calls: 0, images: 0, costUsd: 0 };
const activeProviderStats = () => (PROVIDER === "gemini" ? gemini : xai);
const renders = new Map(); // id -> render metadata (numbers only)
const candidates = new Map(); // id -> [{ buf (stylized), checks, row }]
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function buildPromptInputs(c, baseFile, P, row) {
  const inputs = [{ mimeType: "image/jpeg", dataUrl: `data:image/jpeg;base64,${fs.readFileSync(baseFile).toString("base64")}`, buf: fs.readFileSync(baseFile) }];
  if (P.refBuf) inputs.push({ mimeType: "image/png", dataUrl: P.refUrl, buf: P.refBuf });
  // "osm_mask": true (#138): the OSM land/water map of the frame goes in as an input
  // (the edits endpoint takes up to 5 images). OSM data only, never derived from the render.
  if (P.meta.osm_mask && BASE) throw new Error(`${P.version}: the OSM mask is drawn for detail frames only`);
  if (P.meta.osm_mask) {
    const png = await sharp(osmMaskRegion(c.i * CELL_PX - FRAME_PX / 2, c.j * CELL_PX - FRAME_PX / 2, FRAME_PX), { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).png().toBuffer();
    row.osm_mask_sha256 = crypto.createHash("sha256").update(png).digest("hex");
    inputs.push({ mimeType: "image/png", dataUrl: `data:image/png;base64,${png.toString("base64")}`, buf: png });
  }
  // "neighbour_context": true (#126): the finished neighbours' overlap strips, on grey, go in
  // as the last input, so the model can continue colours and edges across the seams.
  if (P.meta.neighbour_context) {
    const nbs = await finishedNeighbours(c);
    row.neighbour_context = nbs.map((n) => n.id);
    const png = await sharp(neighbourContext(nbs), { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).png().toBuffer();
    inputs.push({ mimeType: "image/png", dataUrl: `data:image/png;base64,${png.toString("base64")}`, buf: png });
  }
  return inputs;
}

async function normalizeGenerated(raw, row) {
  const meta = await sharp(raw).metadata();
  row.native_size = `${meta.width}x${meta.height}`;
  const buf = meta.width === FRAME_PX && meta.height === FRAME_PX ? raw : await sharp(raw).resize(FRAME_PX, FRAME_PX, { fit: "fill" }).png().toBuffer();
  return { buf, nativeWidth: meta.width, nativeHeight: meta.height };
}

async function callXai(c, baseFile, attempt, P) {
  if (xai.calls >= MAX_IMAGES) return null;
  xai.calls++; // counted before the request, so the cap holds even with calls in flight
  const row = {
    ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, attempt, call: xai.calls,
    provider: "xai", prompt_id: P.meta.id, prompt_version: P.version, prompt_sha256: P.sha, reference_sha256: P.refSha,
    model: P.meta.model, resolution: P.meta.resolution, zdr_confirmed: ZDR,
  };
  const inputs = await buildPromptInputs(c, baseFile, P, row);
  const body = { model: P.meta.model, prompt: P.text, n: 1, response_format: "b64_json", resolution: P.meta.resolution };
  if (inputs.length > 1) body.images = inputs.map((im) => ({ url: im.dataUrl })); else body.image = { url: inputs[0].dataUrl };
  const t0 = Date.now();
  let json = {};
  try {
    const resp = await fetch(`${XAI_BASE}/images/edits`, {
      method: "POST",
      headers: { Authorization: `Bearer ${XAI_KEY}`, "Content-Type": "application/json", "User-Agent": "itaverso-pipeline (github.com/jonathanperis)" },
      body: JSON.stringify(body), signal: AbortSignal.timeout(180000),
    });
    json = await resp.json().catch(() => ({}));
    row.http_status = resp.status;
    row.request_id = resp.headers.get("x-request-id") || resp.headers.get("request-id") || json.id || null;
    if (!resp.ok) row.error = mask(JSON.stringify(json).slice(0, 300));
  } catch (e) { row.error = mask(e.message).slice(0, 300); }
  row.latency_ms = Date.now() - t0;
  const ticks = json?.usage?.cost_in_usd_ticks;
  row.cost_usd = Number.isFinite(ticks) ? round(ticks / TICKS_PER_USD) : null;
  // A failed call with no cost field is counted at 0; a successful one at the estimate.
  const d = json?.data?.[0];
  const b64 = d?.b64_json;
  if (row.cost_usd === null && b64) { row.cost_usd = XAI_EST_USD; row.cost_estimated = true; }
  xai.costUsd += row.cost_usd || 0;
  ledgerAppend({ kind: "call", ...row });
  saveRun();
  if (!b64) return { row, buf: null };
  xai.images++;
  const raw = Buffer.from(b64, "base64");
  const { buf, nativeWidth, nativeHeight } = await normalizeGenerated(raw, row);
  return { row, buf, nativeWidth, nativeHeight };
}

async function callGemini(c, baseFile, attempt, P) {
  if (gemini.calls >= MAX_IMAGES) return null;
  gemini.calls++;
  const row = {
    ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, attempt, call: gemini.calls,
    provider: "gemini", prompt_id: P.meta.id, prompt_version: P.version, prompt_sha256: P.sha, reference_sha256: P.refSha,
    model: P.meta.model, resolution: P.meta.resolution,
  };
  const inputs = await buildPromptInputs(c, baseFile, P, row);
  const parts = inputs.map((im) => ({ inline_data: { mime_type: im.mimeType, data: im.buf.toString("base64") } }));
  parts.push({ text: P.text });
  const body = {
    contents: [{ parts }],
    generationConfig: {
      responseModalities: ["TEXT", "IMAGE"],
      imageConfig: { aspectRatio: "1:1", imageSize: String(P.meta.resolution || "1K").toUpperCase() },
    },
  };
  const t0 = Date.now();
  let json = {};
  try {
    const resp = await fetch(`${GEMINI_BASE}/v1beta/models/${encodeURIComponent(P.meta.model)}:generateContent`, {
      method: "POST",
      headers: { "x-goog-api-key": GEMINI_KEY, "Content-Type": "application/json" },
      body: JSON.stringify(body), signal: AbortSignal.timeout(180000),
    });
    json = await resp.json().catch(() => ({}));
    row.http_status = resp.status;
    row.request_id = resp.headers.get("x-request-id") || json?.responseId || null;
    if (!resp.ok) row.error = mask(JSON.stringify(json).slice(0, 300));
  } catch (e) { row.error = mask(e.message).slice(0, 300); }
  row.latency_ms = Date.now() - t0;
  const cand = json?.candidates?.[0] || {};
  const respParts = cand?.content?.parts || [];
  const imgPart = respParts.find((p) => p.inlineData || p.inline_data);
  const inline = imgPart?.inlineData || imgPart?.inline_data;
  const b64 = inline?.data || null;
  if (cand?.finishReason) row.finish_reason = cand.finishReason;
  if (json?.usageMetadata) {
    row.usage_tokens = {
      prompt: json.usageMetadata.promptTokenCount ?? null,
      candidates: json.usageMetadata.candidatesTokenCount ?? null,
      thoughts: json.usageMetadata.thoughtsTokenCount ?? null,
      total: json.usageMetadata.totalTokenCount ?? null,
    };
  }
  if (b64) { row.cost_usd = GEMINI_EST_USD; row.cost_estimated = true; } else { row.cost_usd = 0; }
  gemini.costUsd += row.cost_usd || 0;
  ledgerAppend({ kind: "call", ...row });
  saveRun();
  if (!b64) return { row, buf: null };
  gemini.images++;
  const raw = Buffer.from(b64, "base64");
  const { buf, nativeWidth, nativeHeight } = await normalizeGenerated(raw, row);
  return { row, buf, nativeWidth, nativeHeight };
}

/** One candidate: call, check, log. Returns false when the image cap stops it. */
async function attempt(c, baseFile, P = PRIMARY) {
  const list = candidates.get(c.id) || [];
  candidates.set(c.id, list);
  const n = list.length + 1;
  const r = providerOf(P) === "gemini" ? await callGemini(c, baseFile, n, P) : await callXai(c, baseFile, n, P);
  if (!r) return false;
  if (!r.buf) { r.row.pass = false; r.row.reasons = ["api"]; list.push({ ...r, P, checks: null }); log(`  ${c.id} attempt ${n}: FAIL api ${r.row.http_status} ${r.row.error || ""}`); return true; }
  const checks = await checkFrame(fs.readFileSync(baseFile), r.buf, PRIMARY.refBuf);
  if (r.nativeWidth !== r.nativeHeight) checks.reasons.push("not_square");
  r.row.checks = { geometry: checks.geometry, geometry_best: checks.geometryBest, shift_px: checks.shiftPx, sea_share: checks.seaShare, reference_copy: checks.referenceCopy };
  r.row.reasons = checks.reasons;
  r.row.pass = checks.reasons.length === 0;
  list.push({ ...r, P, checks });
  ledgerAppend({ kind: "checks", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, attempt: n, call: r.row.call,
    provider: providerOf(P), checks: r.row.checks, reasons: r.row.reasons, pass: r.row.pass });
  log(`  ${c.id} attempt ${n}: ${r.row.http_status} ${r.row.latency_ms} ms $${r.row.cost_usd} geometry ${checks.geometry} shift ${checks.shiftPx} ` +
    `sea ${checks.seaShare} refcopy ${checks.referenceCopy} [${P.version}] ${r.row.pass ? "pass" : "FAIL " + checks.reasons.join(",")}`);
  return true;
}

// Once a candidate of a cell copied the reference, the rest of its attempts use the fallback.
const promptFor = (c) => {
  const river = RIVER_P && RIVER_IDS.has(c.id);
  const [P, FB] = river ? [RIVER_P, RIVER_FB] : [PRIMARY, FALLBACK];
  return FB && (candidates.get(c.id) || []).some((x) => x.row.reasons?.includes("reference_copy")) ? FB : P;
};

// Cells rendered whose first xAI call has not started yet. Their first call is reserved:
// retries only run while the cap still leaves room for all of them, and the render loop
// stops before it renders a frame the cap could not stylize.
let waitingFirst = 0;
async function stylizeCell(c, baseFile) {
  waitingFirst--;
  for (let k = 0; k < ATTEMPTS_PER_CELL; k++) {
    if (k > 0 && activeProviderStats().calls + waitingFirst >= MAX_IMAGES) { log(`  ${c.id}: no retry, ${PROVIDER} calls reserved for other cells`); return; }
    if (!(await attempt(c, baseFile, promptFor(c)))) { log(`  ${c.id}: ${PROVIDER} image cap reached`); return; }
    const last = candidates.get(c.id).at(-1);
    if (last.row.pass) return;
    if (last.row.http_status === 429 || !last.row.http_status || last.row.http_status >= 500) await sleep(5000);
  }
}

// tiny promise pool
function pool(limit) {
  let active = 0; const q = [];
  const next = () => { if (active >= limit || !q.length) return; active++; const [fn, res, rej] = q.shift(); fn().then(res, rej).finally(() => { active--; next(); }); };
  return (fn) => new Promise((res, rej) => { q.push([fn, res, rej]); next(); });
}

const tilePath = (c) => path.join(T, c.area, `${c.id}.webp`);
const decodeRaw = async (buf) => (await sharp(buf).removeAlpha().resize(FRAME_PX, FRAME_PX, { fit: "fill" }).raw().toBuffer());
async function finishedNeighbours(c) {
  const out = [];
  for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
    if (!di && !dj) continue;
    const id = (BASE ? baseId : cellId)(c.i + di, c.j + dj), s = state.cells[id];
    if (!s || !["done", "flagged"].includes(s.status) || !byId.has(id)) continue;
    const f = path.join(T, s.file);
    if (fs.existsSync(f)) out.push({ di, dj, id, px: await decodeRaw(fs.readFileSync(f)) });
  }
  return out;
}

let renderer = null;
const outcome = { done: [], flagged: [], notRendered: [], noImage: [] };
let stopReason = null;
try {
  // PIPELINE_MOCK=1 (free self-test only): synthetic renders and a local fake xAI server.
  const { startRenderer } = await import(MOCK ? "./mock.mjs" : "./render.mjs");
  renderer = await startRenderer({ key: GOOGLE_KEY, maxSse: MAX_SSE, requestCap: runCap, log });
  if (MOCK) { XAI_BASE = renderer.xaiBase; GEMINI_BASE = renderer.geminiBase; }
  const run = pool(CONCURRENCY);
  const jobs = [];
  const deadline = Date.now() + RUN_DEADLINE_MIN * 60000;
  for (const c of batch) {
    if (PROCEDURAL_SEA && SEA_IDS.has(c.id)) {
      startReroll(c);
      const buf = await sharp(drawSea(c.i, c.j), { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).png().toBuffer();
      const row = { ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, attempt: 1, call: null,
        prompt_id: null, prompt_version: SEA_MODEL, prompt_sha256: null, reference_sha256: null, model: SEA_MODEL,
        cost_usd: 0, latency_ms: 0, zdr_confirmed: ZDR, reasons: [], pass: true };
      ledgerAppend({ kind: "procedural", ...row });
      candidates.set(c.id, [{ row, buf, checks: null, procedural: true }]);
      renders.set(c.id, { procedural: true, seconds: 0, googleRequests: 0, minGeometricErrorM: null, incomplete: false });
      log(`${c.id} (${c.area}, ring ${c.dist}): open sea, drawn procedurally (${SEA_MODEL})`);
      continue;
    }
    if (activeProviderStats().calls + waitingFirst >= MAX_IMAGES) { stopReason = `${PROVIDER} image cap`; break; }
    if (runCap - renderer.counts.requests < MIN_REQUESTS_PER_CELL) { stopReason = "Google request cap"; break; }
    if (Date.now() > deadline) { stopReason = "run deadline"; break; }
    const file = path.join(RAW, `${c.id}.jpg`);
    startReroll(c);
    let r;
    try { r = await renderer.render(c.i, c.j, file, BASE ? baseCamera(c.i, c.j) : undefined); } catch (e) {
      // A broken browser session would fail every later cell too: stop rendering, keep
      // what is already stylized.
      log(`${c.id}: render failed: ${mask(e?.message || e).slice(0, 300)}`);
      outcome.notRendered.push(c.id); stopReason = "render error"; break;
    } finally { saveRun(); }
    renders.set(c.id, r);
    log(`${c.id} (${c.area}, ring ${c.dist}): render ${r.seconds} s, ${r.googleRequests} requests, min geometric error ${r.minGeometricErrorM} m, empty background ${r.backgroundShare}` +
      `${r.incomplete ? " INCOMPLETE" : ""}`);
    if (r.incomplete) {
      outcome.notRendered.push(c.id);
      if (r.overCap) { stopReason = "Google request cap"; break; }
      // Failed tile loads leave holes, so the frame is not stylized. Many failures mean
      // Google is refusing requests (for example, the trial credit is used up): stop cleanly.
      // One stray failure only skips this cell; 3 or more in one frame stops the run.
      if (r.tilesFailed >= 3) { stopReason = `Google refused ${r.tilesFailed} tile request(s)`; break; }
      continue;
    }
    waitingFirst++;
    jobs.push(run(() => stylizeCell(c, file)));
  }
  // allSettled: one failing job must not drop the others' paid output.
  for (const res of await Promise.allSettled(jobs)) if (res.status === "rejected") log(`stylize job failed: ${mask(res.reason?.stack || res.reason).slice(0, 300)}`);
  await renderer.close();

  // Finalize in tile order: tone match to finished neighbours, seam check, save.
  const t = thresholds();
  for (const c of batch) {
    if (!renders.has(c.id) || renders.get(c.id).incomplete) continue;
    try { await finalizeCell(c, t); } catch (e) {
      log(`${c.id}: finalize failed: ${mask(e?.stack || e).slice(0, 300)}`);
      outcome.noImage.push(c.id);
    }
  }
} catch (e) {
  console.error(`FAILED: ${mask(e?.stack || e)}`);
  process.exitCode = 1;
} finally {
  if (renderer) await renderer.close();
  // re-rolls that produced no new tile (render incomplete or failed, no image, finalize error)
  for (const id of rerollStarted) {
    if (outcome.done.includes(id) || outcome.flagged.includes(id)) continue;
    const c = byId.get(id);
    ledgerAppend({ kind: "reroll_released", ts: new Date().toISOString(), run_id: RUN_ID, cell: id, area: c.area, phase: c.phase,
      reason: outcome.notRendered.includes(id) ? "not rendered" : outcome.noImage.includes(id) ? "no image" : stopReason || "not finalized" });
    log(`${id}: re-roll released (no new tile in this run)`);
  }
  const runRow = saveRun(new Date().toISOString());
  if (BASE) {
    fs.mkdirSync(path.dirname(basePath), { recursive: true });
    fs.writeFileSync(basePath, JSON.stringify({ updated: new Date().toISOString(), grid: "pipeline/base.mjs (#137): base cell = 8 x 8 cells, 1024 px frame, 896 px step, 2 m/px",
      attribution: "3D base data: Google. Image model: xAI Grok Imagine.", cells: Object.fromEntries(Object.entries(state.cells).sort()) }, null, 1) + "\n");
  }
  writeCoverage({ T, state: coverageState, cellsDef, order: detailOrder, runs: [...pastRuns, runRow] });
  const g = runRow.google;
  const summary = [
    `### Tile run ${RUN_ID}`, "",
    `| | |`, `|---|---|`,
    `| Area | ${AREA} |`, `| Provider / model | ${PROVIDER} / ${promptMeta.model} |`, `| Batch | ${batch.length} cells |`,
    `| Done / flagged / not rendered / no image | ${outcome.done.length} / ${outcome.flagged.length} / ${outcome.notRendered.length} / ${outcome.noImage.length} |`,
    `| xAI | ${xai.calls} calls (cap ${PROVIDER === "xai" ? MAX_IMAGES : 0}), ${xai.images} images, $${xai.costUsd.toFixed(2)} (API cost field) |`,
    `| Gemini | ${gemini.calls} calls (cap ${PROVIDER === "gemini" ? MAX_IMAGES : 0}), ${gemini.images} images, ~$${gemini.costUsd.toFixed(2)} (est.) |`,
    `| Google | ${g.root_requests} root requests, est. $${g.est_usd.toFixed(3)} (billed per root); ${g.requests} tile requests ($0, cap ${runCap}) |`,
    `| Google, task total | ${pastGoogleRoots + g.root_requests} root requests, est. $${(pastGoogleEst + g.est_usd).toFixed(3)} of $${GOOGLE_TASK_BUDGET_USD} (incl. ${pastSpend.tiles2d} 2D satellite tiles of photo audits); ${pastGoogleTiles + g.requests} tile requests |`,
    `| Stop reason | ${stopReason || "-"} |`, `| ZDR confirmed | ${ZDR} |`, "",
  ].join("\n");
  log(summary);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary + "\n");
}

/** Run record, rewritten after every render and xAI call so a killed job still has one. */
function saveRun(finished = null) {
  const g = renderer?.counts || { requests: 0, rootRequests: 0, aborted: 0 };
  const row = {
    run_id: RUN_ID, url: RUN_URL, started, finished, area: AREA, provider: PROVIDER, prompt_version: PROMPT_VERSION,
    batch: batch.map((c) => c.id), ...outcome, stop_reason: stopReason,
    xai: { calls: xai.calls, images: xai.images, cost_usd: round(xai.costUsd), cap: PROVIDER === "xai" ? MAX_IMAGES : 0 },
    gemini: { calls: gemini.calls, images: gemini.images, cost_usd: round(gemini.costUsd), cap: PROVIDER === "gemini" ? MAX_IMAGES : 0 },
    google: { requests: g.requests, root_requests: g.rootRequests, aborted: g.aborted, cap: runCap, max_sse: MAX_SSE,
      est_usd: round(g.rootRequests * GOOGLE_USD_PER_ROOT) },
    ledger_lines: ledgerLines, zdr_confirmed: ZDR,
  };
  fs.mkdirSync(RUNS_DIR, { recursive: true });
  fs.writeFileSync(path.join(RUNS_DIR, `${RUN_ID}.json`), mask(JSON.stringify(row, null, 1)) + "\n");
  return row;
}

async function finalizeCell(c, t) {
    const reroll = isReroll(c); // decided before the cell's state is replaced
    const neighbours = await finishedNeighbours(c);
    const evalCand = async (cand) => {
      if (!cand.buf) return null;
      const px = await decodeRaw(cand.buf);
      const r1 = (v) => (v === null ? null : round(v, 1));
      const madBefore = overlapMad(px, neighbours), toneBefore = overlapMad(px, neighbours, 32);
      const tm = toneMatch(px, neighbours);
      const madAfter = overlapMad(tm.px, neighbours), mad = overlapMad(tm.px, neighbours, 32);
      cand.row.seam = { neighbours: neighbours.map((n) => n.id), mad_before: r1(madBefore), mad_after: r1(madAfter),
        tone_mad_before: r1(toneBefore), tone_mad_after: r1(mad) };
      // a procedural sea frame cannot be retried; its seam number is logged only
      if (mad !== null && mad > t.seamMadMax && !cand.procedural) { cand.row.reasons = [...cand.row.reasons, "seam"]; cand.row.pass = false; }
      return { cand, px: tm.px, mad, corrections: tm.corrections };
    };
    let evaluated = [];
    for (const cand of candidates.get(c.id) || []) { const e = await evalCand(cand); if (e) evaluated.push(e); }
    // Seam failures get their remaining automatic retries here, one at a time.
    while (!renders.get(c.id).procedural && !evaluated.some((e) => e.cand.row.pass) && (candidates.get(c.id) || []).length < ATTEMPTS_PER_CELL
      && evaluated.length && evaluated.every((e) => e.cand.row.reasons.every((x) => x === "seam"))) {
      if (!(await attempt(c, path.join(RAW, `${c.id}.jpg`), promptFor(c)))) break;
      const e = await evalCand(candidates.get(c.id).at(-1));
      if (e) evaluated.push(e);
    }
    if (!evaluated.length) { outcome.noImage.push(c.id); return; }
    // a copy of the reference is never preferred over a real drawing, even a failing one
    const score = (e) => (e.cand.row.pass ? 1000 : 0) - (e.cand.row.reasons?.includes("reference_copy") ? 500 : 0)
      + (e.cand.checks?.geometry ?? 0) - (e.mad ?? 0) / 100;
    evaluated.sort((a, b) => score(b) - score(a));
    const best = evaluated[0];
    best.cand.row.selected = true;
    const status = best.cand.row.pass ? "done" : "flagged";
    const file = path.relative(T, tilePath(c));
    fs.mkdirSync(path.dirname(tilePath(c)), { recursive: true });
    const prev = state.cells[c.id];
    if (prev?.file && fs.existsSync(path.join(T, prev.file))) {
      // keep the earlier version of a re-rolled cell
      let hist = path.join(T, c.area, "history", `${c.id}__${prev.prompt_version}__${prev.run_id}${prev.attempt ? `__a${prev.attempt}` : ""}.webp`);
      if (fs.existsSync(hist)) hist = hist.replace(/\.webp$/, `__dup${Date.now()}.webp`); // never overwrite a kept candidate
      fs.mkdirSync(path.dirname(hist), { recursive: true });
      fs.renameSync(path.join(T, prev.file), hist);
    }
    await sharp(best.px, { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).webp({ quality: 90 }).toFile(tilePath(c));
    // re-rolls keep every other candidate too, until the reviewer picks one (qa.mjs)
    const kept = [];
    if (reroll) {
      fs.mkdirSync(path.join(T, c.area, "history"), { recursive: true });
      for (const e of evaluated.slice(1)) {
        const name = `${c.id}__${e.cand.row.prompt_version}__${RUN_ID}__a${e.cand.row.attempt}.webp`;
        await sharp(e.px, { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).webp({ quality: 90 }).toFile(path.join(T, c.area, "history", name));
        kept.push(`${c.area}/history/${name}`);
      }
    }
    const r = renders.get(c.id), row = best.cand.row;
    state.cells[c.id] = {
      i: c.i, j: c.j, area: c.area, issue: c.issue, status, file,
      prompt_version: row.prompt_version, prompt_sha256: row.prompt_sha256, reference_sha256: row.reference_sha256, model: row.model,
      request_id: row.request_id, cost_usd: round((candidates.get(c.id) || []).reduce((s, x) => s + (x.row.cost_usd || 0), 0)),
      attempts: (candidates.get(c.id) || []).length, reasons: row.reasons,
      checks: row.checks, seam: row.seam, tone: best.corrections,
      render: { seconds: r.seconds, google_requests: r.googleRequests, min_geometric_error_m: r.minGeometricErrorM, max_sse: MAX_SSE,
        background_share: r.backgroundShare ?? null },
      zdr_confirmed: ZDR, run_id: RUN_ID, attempt: row.attempt, updated: new Date().toISOString(),
      review: null, // rerolls: set from the ledger by writeCoverage
    };
    outcome[status].push(c.id);
    log(`${c.id}: ${status}, ${state.cells[c.id].attempts} attempt(s), seam MAD ${row.seam.mad_before} -> ${row.seam.mad_after}, tone MAD ${row.seam.tone_mad_before} -> ${row.seam.tone_mad_after}`);
    ledgerAppend({ kind: "selected", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, attempt: row.attempt, call: row.call,
      status, reasons: row.reasons, seam: row.seam, tone: best.corrections, reroll, kept_candidates: kept });
    saveRun();
}
