// Tile generation job runner (#34, #227, #259): base render (#33) -> stylization ->
// in-job checks with retries -> v0 tone match (#35) -> stylized tiles, ledger and coverage
// tracker (#37) in TILES_DIR (a checkout of the `tiles` branch). The seam-resolved
// canonical output and the previews are built afterwards by stitch.mjs (#35).
//
//   node generate.mjs --plan     free: print the next batch and the caps; no paid calls
//   node generate.mjs            PAID: Google tiles + xAI/Gemini. Run only from the
//                                generate-tiles workflow (manual dispatch).
//
// Hard caps (enforced here, clamped so env cannot raise them):
//   MAX_XAI_IMAGES / MAX_GEMINI_IMAGES  image calls per run, every HTTP attempt counts (<= 40)
//   MAX_GOOGLE_REQUESTS                 tile.googleapis.com requests per run
//                                       (<= 15000 for 1024 px, <= 25000 for 2048 px 2x2)
//   GOOGLE_TASK_BUDGET_USD              cumulative Google estimate over tiles/runs/*.json (<= 325)
//   RUN_DEADLINE_MIN                    stop starting new renders after N minutes (<= 40)
//   ATTEMPTS_PER_CELL                   attempts per cell / macro-block in this run (<= 3)
//   manual re-rolls                     max 3 per cell per phase (mask_patch logs kind: "mask_patch"
//                                       without consuming manual reroll slots)
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { FRAME_PX, CELL_PX, cellId } from "./grid.mjs";
import { loadCells, buildOrder, areaKeys } from "./order.mjs";
import { toneMatch, overlapMad, neighbourContext, TONE_VERSION } from "./seams.mjs";
import { checkFrame, thresholds } from "./checks.mjs";
import { SEA_IDS, SEA_MODEL, drawSea } from "./sea.mjs";
import { RIVER_IDS } from "./river.mjs";
import { osmMaskRegion } from "./osmwater.mjs";
import { writeCoverage, readLedger, rerollCounts, rerollMax, loadRerollApprovals } from "./coverage.mjs";
import { BASE_XAI_TOTAL, BASE_GEMINI_TOTAL, BASE_GOOGLE_TOTAL, baseOrder, baseId, baseCamera } from "./base.mjs";
import { googlePrices, googleSpend, loadRunRecords } from "./budget.mjs";
import {
  MACRO_BORDER_LOCK_PX,
  buildGeminiRequest,
  estimateGeminiUsd,
  compositeMask,
  buildCheckerboardMask,
  macro2x2Camera,
  macro2x2Cells,
  sliceMacro2x2,
} from "./gemini-nb3.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..");
const PLAN = process.argv.includes("--plan");

// ---------- configuration and prompts ----------
const num = (name, def, max) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
  return max === undefined ? v : Math.min(v, max);
};
const AREA = process.env.AREA || "centro";
const BASE = AREA === "base";
const CELLS_INPUT = (process.env.CELLS || "").split(/[\s,]+/).filter(Boolean);
const PROMPT_VERSION = (() => {
  const v = process.env.PROMPT_VERSION || "tile-v1";
  const isBasePrompt = v.startsWith("tile-base") || v.startsWith("tile-gemini-base") || v.startsWith("tile-gemini-v2-upscale-base");
  return BASE && !isBasePrompt ? "tile-base-v1" : v;
})();

const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(repo, "tiles-out"));
const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(repo, ".work"));
const T = path.join(TILES_DIR, "tiles");

const XAI_KEY = process.env.XAI_API_KEY || "";
const GEMINI_KEY = process.env.GEMINI_API_KEY || "";
const GOOGLE_KEY = process.env.GOOGLE_MAPS_API_KEY || "";
const mask = (s) => [XAI_KEY, GEMINI_KEY, GOOGLE_KEY].filter(Boolean).reduce((t, k) => t.split(k).join("***"), String(s));
const log = (...a) => console.log(mask(a.join(" ")));
const round = (v, d = 4) => +Number(v).toFixed(d);

function mimeForPath(p) {
  const ext = path.extname(p).toLowerCase();
  if (ext === ".jpg" || ext === ".jpeg") return "image/jpeg";
  if (ext === ".webp") return "image/webp";
  return "image/png";
}

function loadPrompt(version) {
  const meta = JSON.parse(fs.readFileSync(path.join(here, "prompts", `${version}.json`), "utf8"));
  const text = meta.prompt ? fs.readFileSync(path.join(here, "prompts", meta.prompt), "utf8").trim() : "";
  const sha = crypto.createHash("sha256").update(text || JSON.stringify(meta)).digest("hex");
  const P = { version, meta, text, sha, refSha: null, refBuf: null, refUrl: null, refs: [] };

  if (meta.reference) {
    const buf = fs.readFileSync(path.join(repo, meta.reference.path));
    const rsha = crypto.createHash("sha256").update(buf).digest("hex");
    if (rsha !== meta.reference.sha256) throw new Error(`${version}: reference SHA-256 mismatch: ${rsha}`);
    P.refBuf = buf;
    P.refSha = rsha;
    P.refUrl = `data:${mimeForPath(meta.reference.path)};base64,${buf.toString("base64")}`;
    P.refs.push({ path: meta.reference.path, role: "style", sha256: rsha, buf, mimeType: mimeForPath(meta.reference.path) });
  }

  if (Array.isArray(meta.references)) {
    if (P.refs.length + meta.references.length > 14) {
      throw new Error(`${version}: too many references (${P.refs.length + meta.references.length} > 14)`);
    }
    for (const ref of meta.references) {
      const buf = fs.readFileSync(path.join(repo, ref.path));
      const rsha = crypto.createHash("sha256").update(buf).digest("hex");
      if (rsha !== ref.sha256) throw new Error(`${version}: reference ${ref.path} SHA-256 mismatch: ${rsha}`);
      const mimeType = ref.mimeType || mimeForPath(ref.path);
      P.refs.push({ path: ref.path, role: ref.role || "style", sha256: rsha, buf, mimeType });
    }
    if (!P.refBuf && P.refs.length > 0) {
      P.refBuf = P.refs[0].buf;
      P.refSha = P.refs[0].sha256;
      P.refUrl = `data:${P.refs[0].mimeType};base64,${P.refBuf.toString("base64")}`;
    }
  }
  return P;
}

const PRIMARY = loadPrompt(PROMPT_VERSION);
const FALLBACK = PRIMARY.meta.fallback ? loadPrompt(PRIMARY.meta.fallback) : null;
const RIVER_PROMPT_VERSION = (process.env.RIVER_PROMPT_VERSION || "").trim();
const RIVER_P = RIVER_PROMPT_VERSION ? loadPrompt(RIVER_PROMPT_VERSION) : null;
const RIVER_FB = RIVER_P?.meta.fallback ? loadPrompt(RIVER_P.meta.fallback) : null;
const promptMeta = PRIMARY.meta, promptSha = PRIMARY.sha, refSha = PRIMARY.refSha;
const providerOf = (P) => P.meta.provider || (String(P.meta.model || "").startsWith("gemini-") ? "gemini" : "xai");
const PROVIDER = providerOf(PRIMARY);
for (const p of [FALLBACK, RIVER_P, RIVER_FB].filter(Boolean)) {
  if (providerOf(p) !== PROVIDER) throw new Error(`${p.version}: provider ${providerOf(p)} != primary provider ${PROVIDER}`);
}

const MACRO_2X2 = process.env.MACRO_2X2 === "1" || PRIMARY.meta.macro_2x2 === true;
if (BASE && MACRO_2X2) throw new Error("AREA=base cannot run in MACRO_2X2 mode");
const NO_RENDER = process.env.NO_RENDER === "1" || PRIMARY.meta.no_render === true;
const REMASTER = !NO_RENDER && process.env.REMASTER === "1";
const MASK_PATCH = process.env.MASK_PATCH === "1" || PRIMARY.meta.mask_patch === true;
const OUTPUT_SUBDIR = (process.env.OUTPUT_SUBDIR || PRIMARY.meta.output_subdir || "").trim() || null;
const RENDER_FRAME_PX = MACRO_2X2 ? 2048 : FRAME_PX;

const BATCH_SIZE = Math.floor(num("BATCH_SIZE", MACRO_2X2 ? 4 : 6, MACRO_2X2 ? 10 : 30));
let MAX_XAI_IMAGES = Math.floor(num("MAX_XAI_IMAGES", 40, 40));
const MAX_GOOGLE_REQUESTS = NO_RENDER
  ? 0
  : Math.floor(num("MAX_GOOGLE_REQUESTS", RENDER_FRAME_PX >= 2048 ? 25000 : 15000, RENDER_FRAME_PX >= 2048 ? 25000 : 15000));
const PRICES = googlePrices();
const GOOGLE_TASK_BUDGET_USD = PRICES.budgetUsd, GOOGLE_USD_PER_ROOT = PRICES.perRoot;
const MIN_REQUESTS_PER_CELL = Math.floor(num("MIN_REQUESTS_PER_CELL", 600));
const MAX_SSE = num("MAX_SSE", 8, 64);
const CONCURRENCY = Math.max(1, Math.floor(num("CONCURRENCY", 3, 4)));
const RUN_DEADLINE_MIN = num("RUN_DEADLINE_MIN", 30, 40);
const PROCEDURAL_SEA = process.env.PROCEDURAL_SEA !== "0";
const ATTEMPTS_PER_CELL = BASE ? 2 : Math.max(1, Math.floor(num("ATTEMPTS_PER_CELL", 3, 3)));
const MAX_MANUAL_REROLLS = 3;
const REROLL_APPROVALS = loadRerollApprovals();
const maxRerolls = (c) => rerollMax(REROLL_APPROVALS, c.id, c.phase, MAX_MANUAL_REROLLS);
let XAI_BASE = process.env.XAI_BASE_URL || "https://api.x.ai/v1";
let GEMINI_BASE = process.env.GEMINI_BASE_URL || "https://generativelanguage.googleapis.com";
const TICKS_PER_USD = 1e10;
const XAI_EST_USD = 0.08;
const ZDR = process.env.XAI_ZDR_CONFIRMED === "true";
const RUN_ID = process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}` : `local-${Date.now()}`;
const RUN_URL = process.env.GITHUB_RUN_ID
  ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}` : null;
let MAX_IMAGES = PROVIDER === "gemini" ? Math.floor(num("MAX_GEMINI_IMAGES", MAX_XAI_IMAGES, 40)) : MAX_XAI_IMAGES;

// ---------- state on the tiles branch ----------
const cellsDef = loadCells();
const detailOrder = buildOrder(cellsDef);
const order = BASE ? baseOrder() : detailOrder;
const byId = new Map(order.map((c) => [c.id, c]));
const coveragePath = path.join(T, "coverage.json");
const coverageState = fs.existsSync(coveragePath) ? JSON.parse(fs.readFileSync(coveragePath, "utf8")) : { cells: {} };
const basePath = path.join(T, "base", "index.json");
const state = !BASE ? coverageState : fs.existsSync(basePath) ? JSON.parse(fs.readFileSync(basePath, "utf8")) : { cells: {} };
const RUNS_DIR = path.join(T, "runs");
const pastRuns = loadRunRecords(RUNS_DIR, RUN_ID);
const pastSpend = googleSpend(pastRuns, PRICES);
const pastGoogleTiles = pastSpend.tiles, pastGoogleRoots = pastSpend.roots, pastGoogleEst = pastSpend.usd;
const budgetLeft = GOOGLE_TASK_BUDGET_USD - pastGoogleEst >= GOOGLE_USD_PER_ROOT;
let runCap = NO_RENDER ? 0 : (budgetLeft ? MAX_GOOGLE_REQUESTS : 0);
if (BASE) {
  const allBaseCalls = readLedger(T).filter((r) => r.kind === "call" && r.area === "base");
  const usedProvider = allBaseCalls.filter((r) => (r.provider || "xai") === PROVIDER).length;
  const providerCap = PROVIDER === "gemini" ? BASE_GEMINI_TOTAL : BASE_XAI_TOTAL;
  const usedGoogle = pastRuns.filter((r) => r.area === "base").reduce((a, r) => a + (r.google?.requests || 0), 0);
  if (!NO_RENDER) MAX_IMAGES = Math.max(0, Math.min(MAX_IMAGES, providerCap - usedProvider));
  if (!NO_RENDER) runCap = Math.max(0, Math.min(runCap, BASE_GOOGLE_TOTAL - usedGoogle));
  log(`Base layer: ${usedProvider} of ${providerCap} ${PROVIDER} image calls and ${usedGoogle} of ${BASE_GOOGLE_TOTAL} Google tile requests used so far`);
}

// ---------- helper lookups ----------
function findExistingTilePath(c) {
  const rel = state.cells[c.id]?.file;
  const candidatesPaths = [];
  if (PRIMARY.meta.source_stitched === true) {
    candidatesPaths.push(path.join(T, "stitched", BASE ? "base" : c.area, `${c.id}.webp`));
  }
  if (rel) candidatesPaths.push(path.join(T, rel));
  candidatesPaths.push(path.join(T, BASE ? "base" : c.area, `${c.id}.webp`));
  candidatesPaths.push(path.join(T, "stitched", BASE ? "base" : c.area, `${c.id}.webp`));
  return candidatesPaths.find((p) => fs.existsSync(p)) || null;
}

const outSubdirPath = (c) => path.join(T, OUTPUT_SUBDIR, BASE ? "base" : c.area, `${c.id}.webp`);

// ---------- choose the batch ----------
const keys = BASE ? ["base"] : areaKeys(cellsDef, AREA);
const rerollCount = rerollCounts(readLedger(T));
const isReroll = (c) => CELLS_INPUT.length > 0 && Boolean(state.cells[c.id]?.file);
const bypassRerollCap = MASK_PATCH || REMASTER || (NO_RENDER && Boolean(OUTPUT_SUBDIR));

let batch = [];
let macroBlocks = []; // [{ bi, bj, id, key, cells: [], modelCells: [] }]

function groupMacroBlocks(cellList, maxBlocks) {
  const map = new Map();
  const list = [];
  for (const c of cellList) {
    const bi = Math.floor(c.i / 2);
    const bj = Math.floor(c.j / 2);
    const k = `${bi},${bj}`;
    let blk = map.get(k);
    if (!blk) {
      if (maxBlocks && list.length >= maxBlocks) continue;
      blk = { bi, bj, id: `m${bi}_${bj}`, key: k, cells: [], modelCells: [] };
      map.set(k, blk);
      list.push(blk);
    }
    blk.cells.push(c);
    if (!(PROCEDURAL_SEA && SEA_IDS.has(c.id))) blk.modelCells.push(c);
  }
  return list;
}

const targetPromptForCell = (c) => (!BASE && RIVER_P && RIVER_IDS.has(c.id)) ? RIVER_PROMPT_VERSION : PROMPT_VERSION;
const eligibleCell = (c) => {
  if (NO_RENDER) {
    if (PROCEDURAL_SEA && SEA_IDS.has(c.id)) return false;
    if (!findExistingTilePath(c)) return false;
    if (OUTPUT_SUBDIR) return !fs.existsSync(outSubdirPath(c));
    return state.cells[c.id]?.prompt_version !== targetPromptForCell(c);
  }
  if (REMASTER) {
    const st = state.cells[c.id];
    if (!st || st.status !== "done") return false;
    if (PROCEDURAL_SEA && SEA_IDS.has(c.id)) return false;
    return st.prompt_version !== targetPromptForCell(c);
  }
  return !["done", "flagged"].includes(state.cells[c.id]?.status);
};

if (CELLS_INPUT.length) {
  for (const id of CELLS_INPUT) if (!byId.has(id)) throw new Error(`unknown cell ${id}`);
  const picked = order.filter((c) => CELLS_INPUT.includes(c.id)).filter((c) => {
    const n = rerollCount.get(`${c.id}|${c.phase}`) || 0;
    if (!bypassRerollCap && isReroll(c) && n >= maxRerolls(c)) {
      log(`${c.id}: skipped, already ${n} manual re-rolls in phase ${c.phase} (max ${maxRerolls(c)})`);
      return false;
    }
    if (NO_RENDER && !(PROCEDURAL_SEA && SEA_IDS.has(c.id)) && !findExistingTilePath(c)) {
      log(`${c.id}: skipped, no existing stylized frame in ${T}`);
      return false;
    }
    return true;
  });
  if (MACRO_2X2) {
    macroBlocks = groupMacroBlocks(picked, BATCH_SIZE);
    batch = macroBlocks.flatMap((b) => b.cells);
  } else {
    batch = picked.slice(0, BATCH_SIZE);
  }
} else if (MACRO_2X2) {
  const areaPool = order.filter((c) => keys.includes(c.area) && eligibleCell(c));
  const modelPool = areaPool.filter((c) => !(PROCEDURAL_SEA && SEA_IDS.has(c.id)));
  macroBlocks = groupMacroBlocks(modelPool, BATCH_SIZE);
  const selectedIds = new Set(macroBlocks.flatMap((b) => b.cells.map((c) => c.id)));
  const maxRank = macroBlocks.length ? Math.max(...macroBlocks.flatMap((b) => b.cells.map((c) => c.rank))) : Infinity;
  const seaPool = areaPool.filter((c) => PROCEDURAL_SEA && SEA_IDS.has(c.id) && !selectedIds.has(c.id) && (macroBlocks.length ? c.rank <= maxRank : true));
  const seaSelected = macroBlocks.length ? seaPool : seaPool.slice(0, BATCH_SIZE);
  batch = [...macroBlocks.flatMap((b) => b.cells), ...seaSelected].sort((a, b) => a.rank - b.rank);
} else {
  batch = order.filter((c) => keys.includes(c.area) && eligibleCell(c)).slice(0, BATCH_SIZE);
}

log(`Prompt ${PROMPT_VERSION} (sha256 ${promptSha.slice(0, 12)}), reference ${refSha ? refSha.slice(0, 12) : "none"}${PRIMARY.refs.length > 1 ? ` (+${PRIMARY.refs.length - 1} refs)` : ""}, ` +
  `fallback ${FALLBACK ? FALLBACK.version : "none"}, provider ${PROVIDER}, model ${promptMeta.model}, ZDR confirmed: ${ZDR}`);
log(`Mode: macro_2x2=${MACRO_2X2}, no_render=${NO_RENDER}, remaster=${REMASTER}, mask_patch=${MASK_PATCH}, output_subdir=${OUTPUT_SUBDIR || "canonical"}, frame_px=${RENDER_FRAME_PX}`);
log(`River prompt: ${RIVER_P ? `${RIVER_PROMPT_VERSION} for ${batch.filter((c) => RIVER_IDS.has(c.id)).map((c) => c.id).join(" ") || "no cell of this batch"}` : "off"}`);
log(`Area ${AREA} -> ${keys.join(", ")}; batch (${batch.length} cells${MACRO_2X2 ? `, ${macroBlocks.length} 2x2 blocks` : ""}/${BATCH_SIZE}): ${batch.map((c) => c.id).join(" ") || "(none)"}`);
log(`Manual re-rolls in this batch: ${(!bypassRerollCap && batch.filter(isReroll).map((c) => `${c.id} (#${(rerollCount.get(`${c.id}|${c.phase}`) || 0) + 1} of ${maxRerolls(c)})`).join(" ")) || "none"}; ${ATTEMPTS_PER_CELL} attempt(s) per cell`);
log(`Caps: ${MAX_IMAGES} ${PROVIDER} images, ${runCap} Google tile requests this run (runaway guard); Google so far ` +
  `${pastGoogleRoots} root requests = $${pastGoogleEst.toFixed(3)} est. of $${GOOGLE_TASK_BUDGET_USD} (${pastGoogleTiles} tile requests, $0); SSE ${MAX_SSE}, concurrency ${CONCURRENCY}`);
if (PLAN) process.exit(0);
if (!batch.length) { log("Nothing to do: every eligible cell of this area is already complete."); process.exit(0); }
if (!NO_RENDER && runCap < MIN_REQUESTS_PER_CELL) { log("Google task budget reached; not rendering. Needs an owner decision."); process.exit(1); }
const MOCK = process.env.PIPELINE_MOCK === "1";
const PROVIDER_KEY = PROVIDER === "gemini" ? GEMINI_KEY : XAI_KEY;
if (!MOCK && (!PROVIDER_KEY || (!NO_RENDER && !GOOGLE_KEY))) {
  console.error(`${PROVIDER === "gemini" ? "GEMINI_API_KEY" : "XAI_API_KEY"}${NO_RENDER ? "" : " and GOOGLE_MAPS_API_KEY"} are required`);
  process.exit(1);
}

// ---------- run ----------
const RAW = path.join(WORK_DIR, "raw");
fs.mkdirSync(RAW, { recursive: true });
fs.mkdirSync(T, { recursive: true });
const started = new Date().toISOString();
const ledgerPath = path.join(T, "ledger.jsonl");
let ledgerLines = 0;
const ledgerAppend = (row) => { fs.appendFileSync(ledgerPath, mask(JSON.stringify(row)) + "\n"); ledgerLines++; };

const rerollStarted = new Set();
function startReroll(c) {
  if (!isReroll(c)) return;
  if (MASK_PATCH) {
    ledgerAppend({
      kind: "mask_patch", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, phase: c.phase,
      prompt_version: PROMPT_VERSION, attempts_per_cell: ATTEMPTS_PER_CELL, previous: state.cells[c.id].file,
      previous_prompt_version: state.cells[c.id].prompt_version, previous_run_id: state.cells[c.id].run_id,
    });
    return;
  }
  if (OUTPUT_SUBDIR || REMASTER || rerollStarted.has(c.id)) return;
  rerollStarted.add(c.id);
  const n = (rerollCount.get(`${c.id}|${c.phase}`) || 0) + 1;
  ledgerAppend({
    kind: "reroll", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, phase: c.phase, n,
    max: maxRerolls(c), prompt_version: PROMPT_VERSION, attempts_per_cell: ATTEMPTS_PER_CELL, previous: state.cells[c.id].file,
    previous_prompt_version: state.cells[c.id].prompt_version, previous_run_id: state.cells[c.id].run_id,
  });
}

const xai = { calls: 0, images: 0, costUsd: 0 };
const gemini = { calls: 0, images: 0, costUsd: 0 };
const activeProviderStats = () => (PROVIDER === "gemini" ? gemini : xai);
const renders = new Map();
const candidates = new Map();
const baseFiles = new Map();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const decodeRaw = async (buf, px = FRAME_PX) => (await sharp(buf).removeAlpha().resize(px, px, { fit: "fill" }).raw().toBuffer());

async function resolveMaskForCell(c, size = FRAME_PX) {
  const candidatesMask = [
    process.env.MASK_FILE ? path.resolve(process.env.MASK_FILE) : null,
    path.join(process.env.MASK_DIR || path.join(T, "masks"), `${c.id}.png`),
  ].filter(Boolean);
  const hit = candidatesMask.find((p) => fs.existsSync(p));
  if (hit) {
    const buf = fs.readFileSync(hit);
    const meta = await sharp(buf).metadata();
    if (meta.width === size && meta.height === size) return buf;
    return sharp(buf).resize(size, size, { fit: "fill", kernel: "nearest" }).png().toBuffer();
  }
  return buildCheckerboardMask({ left: true, right: true, top: true, bottom: true }, size, 64);
}

/**
 * Build stylized outer [0..192) border strips (`64 px` cropped outer margin + `128 px` seam
 * overlap surviving `sliceMacro2x2`) pasted onto the 2048x2048 base frame where finished
 * neighbours exist, plus a matching #000000/#FFFFFF binary MASK that only locks pixels actually
 * backed by finished stylized neighbours (zero raw Google leakage).
 */
async function buildMacroBorderLock(bi, bj, raw2048Buf) {
  const size = 2048;
  const borderPx = MACRO_BORDER_LOCK_PX;
  const blockIds = new Set(macro2x2Cells(bi, bj).map((m) => m.id));
  const X0 = 2 * bi * CELL_PX - 576;
  const Y0 = 2 * bj * CELL_PX - 576;

  const hasFinished = (ni, nj) => {
    const id = cellId(ni, nj);
    if (blockIds.has(id)) return false;
    const s = state.cells[id];
    return Boolean(s && ["done", "flagged"].includes(s.status) && s.file && fs.existsSync(path.join(T, s.file)));
  };

  const drawnSides = {
    left: hasFinished(2 * bi - 1, 2 * bj) || hasFinished(2 * bi - 1, 2 * bj + 1),
    right: hasFinished(2 * bi + 2, 2 * bj) || hasFinished(2 * bi + 2, 2 * bj + 1),
    top: hasFinished(2 * bi, 2 * bj - 1) || hasFinished(2 * bi + 1, 2 * bj - 1),
    bottom: hasFinished(2 * bi, 2 * bj + 2) || hasFinished(2 * bi + 1, 2 * bj + 2),
  };

  if (!Object.values(drawnSides).some(Boolean)) {
    return { hasMask: false, baseBuf: raw2048Buf, maskBuf: null, neighbourIds: [] };
  }

  const checkerPng = await buildCheckerboardMask(drawnSides, size, borderPx);
  const checkerRaw = await sharp(checkerPng).removeAlpha().greyscale().raw().toBuffer();
  const baseWithBorders = await decodeRaw(raw2048Buf, size);
  const finalMask = Buffer.alloc(size * size * 3, 255);
  const neighbourIds = [];
  let lockedCount = 0;

  for (let nj = 2 * bj - 1; nj <= 2 * bj + 2; nj++) {
    for (let ni = 2 * bi - 1; ni <= 2 * bi + 2; ni++) {
      if (!hasFinished(ni, nj)) continue;
      const id = cellId(ni, nj);
      const nbRgb = await decodeRaw(fs.readFileSync(path.join(T, state.cells[id].file)), FRAME_PX);
      const nx0 = ni * CELL_PX - 512;
      const ny0 = nj * CELL_PX - 512;
      const ix0 = Math.max(X0, nx0);
      const ix1 = Math.min(X0 + size, nx0 + FRAME_PX);
      const iy0 = Math.max(Y0, ny0);
      const iy1 = Math.min(Y0 + size, ny0 + FRAME_PX);
      if (ix0 >= ix1 || iy0 >= iy1) continue;
      let touched = false;
      for (let gy = iy0; gy < iy1; gy++) {
        const my = gy - Y0, ny = gy - ny0;
        for (let gx = ix0; gx < ix1; gx++) {
          const mx = gx - X0, nx = gx - nx0;
          const mIdx = my * size + mx;
          if (checkerRaw[mIdx] > 127) continue;
          const dst = mIdx * 3;
          const src = (ny * FRAME_PX + nx) * 3;
          baseWithBorders[dst] = nbRgb[src];
          baseWithBorders[dst + 1] = nbRgb[src + 1];
          baseWithBorders[dst + 2] = nbRgb[src + 2];
          finalMask[dst] = 0;
          finalMask[dst + 1] = 0;
          finalMask[dst + 2] = 0;
          lockedCount++;
          touched = true;
        }
      }
      if (touched) neighbourIds.push(id);
    }
  }

  if (!lockedCount) {
    return { hasMask: false, baseBuf: raw2048Buf, maskBuf: null, neighbourIds: [] };
  }

  const [baseBuf, maskBuf] = await Promise.all([
    sharp(baseWithBorders, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer(),
    sharp(finalMask, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer(),
  ]);
  return { hasMask: true, baseBuf, maskBuf, neighbourIds };
}

async function buildSingleBorderLock(c, rawBuf) {
  const size = FRAME_PX;
  const borderPx = (FRAME_PX - CELL_PX) / 2; // 64 px overlap zone backed by finished neighbours
  const nbs = await finishedNeighbours(c);
  if (!nbs.length) {
    return { hasMask: false, baseBuf: rawBuf, maskBuf: null, neighbourIds: [] };
  }
  const baseWithBorders = await decodeRaw(rawBuf, size);
  const finalMask = Buffer.alloc(size * size * 3, 255);
  const X0 = c.i * CELL_PX - 512;
  const Y0 = c.j * CELL_PX - 512;
  const neighbourIds = [];
  let lockedCount = 0;

  for (const nb of nbs) {
    const ni = c.i + nb.di, nj = c.j + nb.dj;
    const nx0 = ni * CELL_PX - 512, ny0 = nj * CELL_PX - 512;
    const ix0 = Math.max(X0, nx0), ix1 = Math.min(X0 + size, nx0 + FRAME_PX);
    const iy0 = Math.max(Y0, ny0), iy1 = Math.min(Y0 + size, ny0 + FRAME_PX);
    let touched = false;
    for (let gy = iy0; gy < iy1; gy++) {
      const my = gy - Y0, ny = gy - ny0;
      const inOuterY = my < borderPx || my >= size - borderPx;
      for (let gx = ix0; gx < ix1; gx++) {
        const mx = gx - X0, nx = gx - nx0;
        const inOuterX = mx < borderPx || mx >= size - borderPx;
        if (!inOuterX && !inOuterY) continue;
        const dst = (my * size + mx) * 3;
        const src = (ny * FRAME_PX + nx) * 3;
        baseWithBorders[dst] = nb.px[src];
        baseWithBorders[dst + 1] = nb.px[src + 1];
        baseWithBorders[dst + 2] = nb.px[src + 2];
        finalMask[dst] = 0;
        finalMask[dst + 1] = 0;
        finalMask[dst + 2] = 0;
        lockedCount++;
        touched = true;
      }
    }
    if (touched) neighbourIds.push(nb.id);
  }
  if (!lockedCount) {
    return { hasMask: false, baseBuf: rawBuf, maskBuf: null, neighbourIds: [] };
  }
  const [baseBuf, maskBuf] = await Promise.all([
    sharp(baseWithBorders, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer(),
    sharp(finalMask, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer(),
  ]);
  return { hasMask: true, baseBuf, maskBuf, neighbourIds };
}

/**
 * Assemble a 2048x2048 composite of existing stylized tiles for no_render 2x2 runs (e.g. night-2x2).
 */
async function buildNoRenderMacro2x2Input(bi, bj) {
  const size = 2048;
  const canvas = Buffer.alloc(size * size * 3, 28);
  const X0 = 2 * bi * CELL_PX - 576;
  const Y0 = 2 * bj * CELL_PX - 576;

  for (let nj = 2 * bj - 1; nj <= 2 * bj + 2; nj++) {
    for (let ni = 2 * bi - 1; ni <= 2 * bi + 2; ni++) {
      const id = cellId(ni, nj);
      const stub = byId.get(id) || { id, i: ni, j: nj, area: "outer" };
      const existing = findExistingTilePath(stub);
      let tileRgb = null;
      let tileSize = FRAME_PX;
      let tx0 = ni * CELL_PX - 512;
      let ty0 = nj * CELL_PX - 512;
      if (existing) {
        if (existing.includes(`${path.sep}stitched${path.sep}`)) {
          tileRgb = await decodeRaw(fs.readFileSync(existing), CELL_PX);
          tileSize = CELL_PX;
          tx0 = ni * CELL_PX - 448;
          ty0 = nj * CELL_PX - 448;
        } else {
          tileRgb = await decodeRaw(fs.readFileSync(existing), FRAME_PX);
        }
      } else if (SEA_IDS.has(id)) {
        tileRgb = drawSea(ni, nj);
      }
      if (!tileRgb) continue;
      const ix0 = Math.max(X0, tx0);
      const ix1 = Math.min(X0 + size, tx0 + tileSize);
      const iy0 = Math.max(Y0, ty0);
      const iy1 = Math.min(Y0 + size, ty0 + tileSize);
      for (let gy = iy0; gy < iy1; gy++) {
        const my = gy - Y0, ty = gy - ty0;
        for (let gx = ix0; gx < ix1; gx++) {
          const mx = gx - X0, tx = gx - tx0;
          const dst = (my * size + mx) * 3;
          const src = (ty * tileSize + tx) * 3;
          canvas[dst] = tileRgb[src];
          canvas[dst + 1] = tileRgb[src + 1];
          canvas[dst + 2] = tileRgb[src + 2];
        }
      }
    }
  }
  return sharp(canvas, { raw: { width: size, height: size, channels: 3 } }).png().toBuffer();
}

async function buildPromptInputs(c, baseFile, P, row, opts = {}) {
  const { macroBlock = null } = opts;
  const rawBuf = fs.readFileSync(baseFile);
  const rawMime = mimeForPath(baseFile);
  const isUpscale = String(P.meta.task || "").toUpperCase() === "UPSCALE";

  if (isUpscale) {
    const meta = await sharp(rawBuf).metadata();
    const pngBuf = rawMime === "image/png" ? rawBuf : await sharp(rawBuf).png().toBuffer();
    return [{ mimeType: "image/png", dataUrl: `data:image/png;base64,${pngBuf.toString("base64")}`, buf: pngBuf, width: meta.width, height: meta.height }];
  }

  let primaryBuf = rawBuf;
  let primaryMime = rawMime;
  let primaryRefType = null;
  let maskBuf = null;

  if (macroBlock && P.meta.mask_border_lock === true && !NO_RENDER) {
    const locked = await buildMacroBorderLock(macroBlock.bi, macroBlock.bj, rawBuf);
    if (locked.hasMask) {
      primaryBuf = locked.baseBuf;
      primaryMime = "image/png";
      primaryRefType = "BASE_IMAGE";
      maskBuf = locked.maskBuf;
      row.mask_border_lock = locked.neighbourIds;
    }
  } else if (!macroBlock && P.meta.mask_border_lock === true && !NO_RENDER) {
    const locked = await buildSingleBorderLock(c, rawBuf);
    if (locked.hasMask) {
      primaryBuf = locked.baseBuf;
      primaryMime = "image/png";
      primaryRefType = "BASE_IMAGE";
      maskBuf = locked.maskBuf;
      row.mask_border_lock = locked.neighbourIds;
    }
  } else if (!macroBlock && (P.meta.mask_patch === true || MASK_PATCH)) {
    primaryBuf = rawMime === "image/png" ? rawBuf : await sharp(rawBuf).png().toBuffer();
    primaryMime = "image/png";
    primaryRefType = "BASE_IMAGE";
    maskBuf = await resolveMaskForCell(c, FRAME_PX);
    row.mask_patch = true;
  }

  const inputs = [{
    mimeType: primaryMime,
    dataUrl: `data:${primaryMime};base64,${primaryBuf.toString("base64")}`,
    buf: primaryBuf,
    ...(primaryRefType ? { referenceType: primaryRefType } : {}),
  }];

  for (const r of P.refs) {
    inputs.push({
      mimeType: r.mimeType,
      dataUrl: `data:${r.mimeType};base64,${r.buf.toString("base64")}`,
      buf: r.buf,
    });
  }

  if (P.meta.osm_mask && BASE) throw new Error(`${P.version}: the OSM mask is drawn for detail frames only`);
  if (P.meta.osm_mask) {
    const ox = macroBlock ? 2 * macroBlock.bi * CELL_PX - 576 : c.i * CELL_PX - FRAME_PX / 2;
    const oy = macroBlock ? 2 * macroBlock.bj * CELL_PX - 576 : c.j * CELL_PX - FRAME_PX / 2;
    const dim = macroBlock ? 2048 : FRAME_PX;
    const png = await sharp(osmMaskRegion(ox, oy, dim), { raw: { width: dim, height: dim, channels: 3 } }).png().toBuffer();
    row.osm_mask_sha256 = crypto.createHash("sha256").update(png).digest("hex");
    inputs.push({ mimeType: "image/png", dataUrl: `data:image/png;base64,${png.toString("base64")}`, buf: png });
  }

  if (P.meta.neighbour_context && !macroBlock) {
    const nbs = await finishedNeighbours(c);
    row.neighbour_context = nbs.map((n) => n.id);
    const png = await sharp(neighbourContext(nbs), { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).png().toBuffer();
    inputs.push({ mimeType: "image/png", dataUrl: `data:image/png;base64,${png.toString("base64")}`, buf: png });
  }

  if (maskBuf) {
    inputs.push({
      mimeType: "image/png",
      dataUrl: `data:image/png;base64,${maskBuf.toString("base64")}`,
      buf: maskBuf,
      referenceType: "MASK",
    });
  }

  return inputs;
}

async function normalizeGenerated(raw, row, targetPx = FRAME_PX) {
  const meta = await sharp(raw).metadata();
  row.native_size = `${meta.width}x${meta.height}`;
  row.target_px = targetPx;
  const buf = meta.width === targetPx && meta.height === targetPx
    ? raw
    : await sharp(raw).resize(targetPx, targetPx, { fit: "fill" }).png().toBuffer();
  return { buf, nativeWidth: meta.width, nativeHeight: meta.height };
}

async function callXai(c, baseFile, attempt, P) {
  if (xai.calls >= MAX_IMAGES) return null;
  xai.calls++;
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
  const d = json?.data?.[0];
  const b64 = d?.b64_json;
  if (row.cost_usd === null && b64) { row.cost_usd = XAI_EST_USD; row.cost_estimated = true; }
  xai.costUsd += row.cost_usd || 0;
  ledgerAppend({ kind: "call", ...row });
  saveRun();
  if (!b64) return { row, buf: null };
  xai.images++;
  const raw = Buffer.from(b64, "base64");
  const { buf, nativeWidth, nativeHeight } = await normalizeGenerated(raw, row, FRAME_PX);
  return { row, buf, nativeWidth, nativeHeight };
}

async function callGemini(c, baseFile, attempt, P, opts = {}) {
  if (gemini.calls >= MAX_IMAGES) return null;
  gemini.calls++;
  const targetRes = String(P.meta.resolution || (opts.macroBlock ? "2K" : "1K")).toUpperCase();
  const targetPx = P.meta.target_px || (targetRes === "2K" ? 2048 : targetRes === "4K" ? 4096 : FRAME_PX);
  const taskUpper = P.meta.task ? String(P.meta.task).toUpperCase() : null;
  const row = {
    ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, attempt, call: gemini.calls,
    provider: "gemini", prompt_id: P.meta.id, prompt_version: P.version, prompt_sha256: P.sha, reference_sha256: P.refSha,
    model: P.meta.model, resolution: targetRes,
    ...(opts.macroBlock ? { macro_block: opts.macroBlock.id, macro_cells: opts.macroBlock.modelCells.map((m) => m.id) } : {}),
  };
  const inputs = await buildPromptInputs(c, baseFile, P, row, opts);
  const body = buildGeminiRequest({
    model: P.meta.model,
    text: P.text,
    inputs,
    resolution: targetRes,
    task: taskUpper,
    background: P.meta.background || null,
    mimeType: P.meta.output_mime_type || null,
    thinkingLevel: P.meta.thinking_level || null,
    grounding: Boolean(P.meta.grounding),
    aspectRatio: taskUpper === "UPSCALE" ? null : (P.meta.aspect_ratio || "1:1"),
  });
  const callTimeoutMs = taskUpper === "UPSCALE" || taskUpper === "SVG_LAYERING" ? 300000 : 180000;
  const t0 = Date.now();
  let json = {};
  try {
    const resp = await fetch(`${GEMINI_BASE}/v1beta/models/${encodeURIComponent(P.meta.model)}:generateContent`, {
      method: "POST",
      headers: { "x-goog-api-key": GEMINI_KEY, "Content-Type": "application/json" },
      body: JSON.stringify(body), signal: AbortSignal.timeout(callTimeoutMs),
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
  if (b64) {
    row.cost_usd = estimateGeminiUsd(json?.usageMetadata, { resolution: targetRes, batch: false, imageCount: 1 });
    if (!json?.usageMetadata) row.cost_estimated = true;
  } else {
    row.cost_usd = 0;
  }
  gemini.costUsd += row.cost_usd || 0;
  ledgerAppend({ kind: "call", ...row });
  saveRun();
  if (!b64) return { row, buf: null };
  gemini.images++;
  const raw = Buffer.from(b64, "base64");
  let { buf, nativeWidth, nativeHeight } = await normalizeGenerated(raw, row, targetPx);
  const maskInput = inputs.find((im) => im.referenceType === "MASK");
  const baseInput = inputs.find((im) => im.referenceType === "BASE_IMAGE") || inputs[0];
  if (maskInput && baseInput) {
    buf = await compositeMask(baseInput.buf, buf, maskInput.buf, { width: targetPx, height: targetPx });
  }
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

const macroAttempts = new Map(); // blk.id -> count
async function attemptMacro(blk, baseFile2048, P = PRIMARY) {
  if (providerOf(P) !== "gemini") throw new Error("MACRO_2X2 requires a Gemini prompt");
  const n = (macroAttempts.get(blk.id) || 0) + 1;
  const primaryCell = blk.modelCells[0];
  const r = await callGemini(primaryCell, baseFile2048, n, P, { macroBlock: blk });
  if (!r) return false;
  macroAttempts.set(blk.id, n);
  if (!r.buf) {
    r.row.pass = false; r.row.reasons = ["api"];
    for (const c of blk.modelCells) {
      const list = candidates.get(c.id) || [];
      candidates.set(c.id, list);
      list.push({ row: { ...r.row, cell: c.id, area: c.area, attempt: n }, buf: null, P, checks: null, macroBlock: blk.id });
    }
    log(`  ${blk.id} (${blk.modelCells.map((c) => c.id).join(",")}) attempt ${n}: FAIL api ${r.row.http_status} ${r.row.error || ""}`);
    return true;
  }

  const checks = await checkFrame(fs.readFileSync(baseFile2048), r.buf, PRIMARY.refBuf);
  if (r.nativeWidth !== r.nativeHeight) checks.reasons.push("not_square");
  const checkSummary = { geometry: checks.geometry, geometry_best: checks.geometryBest, shift_px: checks.shiftPx, sea_share: checks.seaShare, reference_copy: checks.referenceCopy };
  const pass = checks.reasons.length === 0;
  const slices = await sliceMacro2x2(r.buf);
  const perCellCost = round((r.row.cost_usd || 0) / blk.modelCells.length);

  for (const c of blk.modelCells) {
    const slot = c.j - 2 * blk.bj === 0 ? (c.i - 2 * blk.bi === 0 ? "tl" : "tr") : (c.i - 2 * blk.bi === 0 ? "bl" : "br");
    const cellRow = {
      ...r.row, cell: c.id, area: c.area, attempt: n,
      cost_usd: perCellCost, target_px: FRAME_PX, macro_slot: slot,
      checks: checkSummary, reasons: [...checks.reasons], pass,
    };
    const list = candidates.get(c.id) || [];
    candidates.set(c.id, list);
    list.push({ row: cellRow, buf: slices[slot], P, checks, macroBlock: blk.id });
    ledgerAppend({
      kind: "checks", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, attempt: n, call: r.row.call,
      provider: "gemini", macro_block: blk.id, macro_slot: slot, checks: checkSummary, reasons: checks.reasons, pass,
    });
  }
  log(`  ${blk.id} (${blk.modelCells.map((c) => c.id).join(",")}) attempt ${n}: ${r.row.http_status} ${r.row.latency_ms} ms $${r.row.cost_usd} geometry ${checks.geometry} shift ${checks.shiftPx} ` +
    `sea ${checks.seaShare} refcopy ${checks.referenceCopy} [${P.version}] ${pass ? "pass" : "FAIL " + checks.reasons.join(",")}`);
  return true;
}

const promptFor = (c) => {
  const river = RIVER_P && RIVER_IDS.has(c.id);
  const [P, FB] = river ? [RIVER_P, RIVER_FB] : [PRIMARY, FALLBACK];
  return FB && (candidates.get(c.id) || []).some((x) => x.row.reasons?.includes("reference_copy")) ? FB : P;
};
const macroPromptFor = (blk) => {
  const river = RIVER_P && blk.modelCells.some((c) => RIVER_IDS.has(c.id));
  const [P, FB] = river ? [RIVER_P, RIVER_FB] : [PRIMARY, FALLBACK];
  const refCopy = blk.modelCells.some((c) => (candidates.get(c.id) || []).some((x) => x.row.reasons?.includes("reference_copy")));
  return FB && refCopy ? FB : P;
};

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

async function stylizeMacroBlock(blk, baseFile2048) {
  waitingFirst--;
  for (let k = 0; k < ATTEMPTS_PER_CELL; k++) {
    if (k > 0 && activeProviderStats().calls + waitingFirst >= MAX_IMAGES) { log(`  ${blk.id}: no retry, ${PROVIDER} calls reserved for other blocks`); return; }
    if (!(await attemptMacro(blk, baseFile2048, macroPromptFor(blk)))) { log(`  ${blk.id}: ${PROVIDER} image cap reached`); return; }
    const last = candidates.get(blk.modelCells[0].id).at(-1);
    if (last.row.pass) return;
    if (last.row.http_status === 429 || !last.row.http_status || last.row.http_status >= 500) await sleep(5000);
  }
}

function pool(limit) {
  let active = 0; const q = [];
  const next = () => { if (active >= limit || !q.length) return; active++; const [fn, res, rej] = q.shift(); fn().then(res, rej).finally(() => { active--; next(); }); };
  return (fn) => new Promise((res, rej) => { q.push([fn, res, rej]); next(); });
}

const tilePath = (c) => path.join(T, c.area, `${c.id}.webp`);
async function finishedNeighbours(c) {
  const out = [];
  for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
    if (!di && !dj) continue;
    const id = (BASE ? baseId : cellId)(c.i + di, c.j + dj), s = state.cells[id];
    if (!s || !["done", "flagged"].includes(s.status) || !byId.has(id)) continue;
    const f = path.join(T, s.file);
    if (fs.existsSync(f)) out.push({ di, dj, id, px: await decodeRaw(fs.readFileSync(f), FRAME_PX) });
  }
  return out;
}

let renderer = null;
const outcome = { done: [], flagged: [], notRendered: [], noImage: [] };
let stopReason = null;
try {
  if (!NO_RENDER || MOCK) {
    const { startRenderer } = await import(MOCK ? "./mock.mjs" : "./render.mjs");
    renderer = await startRenderer({ key: GOOGLE_KEY, maxSse: MAX_SSE, requestCap: runCap, framePx: RENDER_FRAME_PX, log });
    if (MOCK) { XAI_BASE = renderer.xaiBase; GEMINI_BASE = renderer.geminiBase; }
  }
  const run = pool(CONCURRENCY);
  const jobs = [];
  const deadline = Date.now() + RUN_DEADLINE_MIN * 60000;

  // First draw any procedural sea cells in batch.
  for (const c of batch) {
    if (!(PROCEDURAL_SEA && SEA_IDS.has(c.id))) continue;
    startReroll(c);
    const buf = await sharp(drawSea(c.i, c.j), { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).png().toBuffer();
    const row = {
      ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, area: c.area, attempt: 1, call: null,
      prompt_id: null, prompt_version: SEA_MODEL, prompt_sha256: null, reference_sha256: null, model: SEA_MODEL,
      cost_usd: 0, latency_ms: 0, zdr_confirmed: ZDR, reasons: [], pass: true, target_px: FRAME_PX,
    };
    ledgerAppend({ kind: "procedural", ...row });
    candidates.set(c.id, [{ row, buf, checks: null, procedural: true }]);
    renders.set(c.id, { procedural: true, seconds: 0, googleRequests: 0, minGeometricErrorM: null, incomplete: false });
    log(`${c.id} (${c.area}, ring ${c.dist}): open sea, drawn procedurally (${SEA_MODEL})`);
  }

  if (MACRO_2X2) {
    for (const blk of macroBlocks) {
      if (!blk.modelCells.length) continue;
      if (activeProviderStats().calls + waitingFirst >= MAX_IMAGES) { stopReason = `${PROVIDER} image cap`; break; }
      if (!NO_RENDER && runCap - renderer.counts.requests < MIN_REQUESTS_PER_CELL) { stopReason = "Google request cap"; break; }
      if (Date.now() > deadline) { stopReason = "run deadline"; break; }
      const file = path.join(RAW, `${blk.id}.${NO_RENDER ? "png" : "jpg"}`);
      for (const c of blk.modelCells) startReroll(c);
      let r;
      if (NO_RENDER) {
        const compBuf = await buildNoRenderMacro2x2Input(blk.bi, blk.bj);
        fs.writeFileSync(file, compBuf);
        r = { seconds: 0, googleRequests: 0, minGeometricErrorM: null, backgroundShare: 0, incomplete: false, macroBlock: blk.id };
      } else {
        try { r = await renderer.render(blk.bi, blk.bj, file, macro2x2Camera(blk.bi, blk.bj)); } catch (e) {
          log(`${blk.id}: render failed: ${mask(e?.message || e).slice(0, 300)}`);
          for (const c of blk.modelCells) outcome.notRendered.push(c.id);
          stopReason = "render error"; break;
        } finally { saveRun(); }
        log(`${blk.id} (${blk.modelCells.map((c) => c.id).join(",")}): 2x2 render ${r.seconds} s, ${r.googleRequests} requests, min geometric error ${r.minGeometricErrorM} m, empty background ${r.backgroundShare}` +
          `${r.incomplete ? " INCOMPLETE" : ""}`);
        if (r.incomplete) {
          for (const c of blk.modelCells) outcome.notRendered.push(c.id);
          if (r.overCap) { stopReason = "Google request cap"; break; }
          if (r.tilesFailed >= 3) { stopReason = `Google refused ${r.tilesFailed} tile request(s)`; break; }
          continue;
        }
      }
      for (const c of blk.modelCells) {
        renders.set(c.id, { ...r, macroBlock: blk.id });
        baseFiles.set(c.id, file);
      }
      waitingFirst++;
      jobs.push(run(() => stylizeMacroBlock(blk, file)));
    }
  } else {
    for (const c of batch) {
      if (PROCEDURAL_SEA && SEA_IDS.has(c.id)) continue;
      if (activeProviderStats().calls + waitingFirst >= MAX_IMAGES) { stopReason = `${PROVIDER} image cap`; break; }
      if (!NO_RENDER && runCap - renderer.counts.requests < MIN_REQUESTS_PER_CELL) { stopReason = "Google request cap"; break; }
      if (Date.now() > deadline) { stopReason = "run deadline"; break; }

      startReroll(c);
      let file;
      let r;
      if (NO_RENDER) {
        file = findExistingTilePath(c);
        if (!file) { outcome.notRendered.push(c.id); continue; }
        r = { seconds: 0, googleRequests: 0, minGeometricErrorM: null, backgroundShare: 0, incomplete: false };
      } else {
        file = path.join(RAW, `${c.id}.jpg`);
        try { r = await renderer.render(c.i, c.j, file, BASE ? baseCamera(c.i, c.j) : undefined); } catch (e) {
          log(`${c.id}: render failed: ${mask(e?.message || e).slice(0, 300)}`);
          outcome.notRendered.push(c.id); stopReason = "render error"; break;
        } finally { saveRun(); }
        log(`${c.id} (${c.area}, ring ${c.dist}): render ${r.seconds} s, ${r.googleRequests} requests, min geometric error ${r.minGeometricErrorM} m, empty background ${r.backgroundShare}` +
          `${r.incomplete ? " INCOMPLETE" : ""}`);
        if (r.incomplete) {
          outcome.notRendered.push(c.id);
          if (r.overCap) { stopReason = "Google request cap"; break; }
          if (r.tilesFailed >= 3) { stopReason = `Google refused ${r.tilesFailed} tile request(s)`; break; }
          continue;
        }
      }
      renders.set(c.id, r);
      baseFiles.set(c.id, file);
      waitingFirst++;
      jobs.push(run(() => stylizeCell(c, file)));
    }
  }

  for (const res of await Promise.allSettled(jobs)) if (res.status === "rejected") log(`stylize job failed: ${mask(res.reason?.stack || res.reason).slice(0, 300)}`);
  if (renderer) await renderer.close();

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
  for (const id of rerollStarted) {
    if (outcome.done.includes(id) || outcome.flagged.includes(id)) continue;
    const c = byId.get(id);
    ledgerAppend({
      kind: "reroll_released", ts: new Date().toISOString(), run_id: RUN_ID, cell: id, area: c.area, phase: c.phase,
      reason: outcome.notRendered.includes(id) ? "not rendered" : outcome.noImage.includes(id) ? "no image" : stopReason || "not finalized",
    });
    log(`${id}: re-roll released (no new tile in this run)`);
  }
  const runRow = saveRun(new Date().toISOString());
  if (BASE && !OUTPUT_SUBDIR) {
    fs.mkdirSync(path.dirname(basePath), { recursive: true });
    fs.writeFileSync(basePath, JSON.stringify({
      updated: new Date().toISOString(), grid: "pipeline/base.mjs (#137): base cell = 8 x 8 cells, 1024 px frame, 896 px step, 2 m/px",
      attribution: "3D base data: Google. Image model: Google Gemini / xAI Grok Imagine.", cells: Object.fromEntries(Object.entries(state.cells).sort()),
    }, null, 1) + "\n");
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

function saveRun(finished = null) {
  const g = NO_RENDER ? { requests: 0, rootRequests: 0, aborted: 0 } : (renderer?.counts || { requests: 0, rootRequests: 0, aborted: 0 });
  const row = {
    run_id: RUN_ID, url: RUN_URL, started, finished, area: AREA, provider: PROVIDER, prompt_version: PROMPT_VERSION,
    macro_2x2: MACRO_2X2, no_render: NO_RENDER, ...(OUTPUT_SUBDIR ? { output_subdir: OUTPUT_SUBDIR } : {}),
    batch: batch.map((c) => c.id), ...outcome, stop_reason: stopReason,
    xai: { calls: xai.calls, images: xai.images, cost_usd: round(xai.costUsd), cap: PROVIDER === "xai" ? MAX_IMAGES : 0 },
    gemini: { calls: gemini.calls, images: gemini.images, cost_usd: round(gemini.costUsd), cap: PROVIDER === "gemini" ? MAX_IMAGES : 0 },
    google: {
      requests: g.requests, root_requests: g.rootRequests, aborted: g.aborted, cap: runCap, max_sse: MAX_SSE,
      est_usd: round(g.rootRequests * GOOGLE_USD_PER_ROOT),
    },
    ledger_lines: ledgerLines, zdr_confirmed: ZDR,
  };
  fs.mkdirSync(RUNS_DIR, { recursive: true });
  fs.writeFileSync(path.join(RUNS_DIR, `${RUN_ID}.json`), mask(JSON.stringify(row, null, 1)) + "\n");
  return row;
}

async function finalizeCell(c, t) {
  const reroll = isReroll(c);
  const neighbours = OUTPUT_SUBDIR ? [] : await finishedNeighbours(c);
  const evalCand = async (cand) => {
    if (!cand.buf) return null;
    const targetPx = cand.row.target_px || FRAME_PX;
    if (OUTPUT_SUBDIR || targetPx !== FRAME_PX) {
      const px = await decodeRaw(cand.buf, targetPx);
      return { cand, px, targetPx, mad: null, corrections: [] };
    }
    const px = await decodeRaw(cand.buf, FRAME_PX);
    const r1 = (v) => (v === null ? null : round(v, 1));
    const madBefore = overlapMad(px, neighbours), toneBefore = overlapMad(px, neighbours, 32);
    const tm = toneMatch(px, neighbours);
    const madAfter = overlapMad(tm.px, neighbours), mad = overlapMad(tm.px, neighbours, 32);
    cand.row.seam = {
      neighbours: neighbours.map((n) => n.id), mad_before: r1(madBefore), mad_after: r1(madAfter),
      tone_mad_before: r1(toneBefore), tone_mad_after: r1(mad),
    };
    if (mad !== null && mad > t.seamMadMax && !cand.procedural) {
      cand.row.reasons = [...cand.row.reasons, "seam"];
      cand.row.pass = false;
    }
    return { cand, px: tm.px, targetPx: FRAME_PX, mad, corrections: tm.corrections };
  };

  let evaluated = [];
  for (const cand of candidates.get(c.id) || []) {
    const e = await evalCand(cand);
    if (e) evaluated.push(e);
  }
  const fromMacro = (candidates.get(c.id) || []).some((x) => x.macroBlock);
  while (
    !fromMacro &&
    !OUTPUT_SUBDIR &&
    !renders.get(c.id).procedural &&
    !evaluated.some((e) => e.cand.row.pass) &&
    (candidates.get(c.id) || []).length < ATTEMPTS_PER_CELL &&
    evaluated.length &&
    evaluated.every((e) => e.cand.row.reasons.every((x) => x === "seam"))
  ) {
    const baseFile = baseFiles.get(c.id) || path.join(RAW, `${c.id}.jpg`);
    if (!(await attempt(c, baseFile, promptFor(c)))) break;
    const e = await evalCand(candidates.get(c.id).at(-1));
    if (e) evaluated.push(e);
  }
  if (!evaluated.length) { outcome.noImage.push(c.id); return; }

  const score = (e) => (e.cand.row.pass ? 1000 : 0) - (e.cand.row.reasons?.includes("reference_copy") ? 500 : 0)
    + (e.cand.checks?.geometry ?? 0) - (e.mad ?? 0) / 100;
  evaluated.sort((a, b) => score(b) - score(a));
  const best = evaluated[0];
  best.cand.row.selected = true;
  const status = best.cand.row.pass ? "done" : "flagged";
  const row = best.cand.row;

  if (OUTPUT_SUBDIR) {
    const dst = outSubdirPath(c);
    const rel = path.relative(T, dst);
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    await sharp(best.px, { raw: { width: best.targetPx, height: best.targetPx, channels: 3 } }).webp({ quality: 92 }).toFile(dst);
    outcome[status].push(c.id);
    log(`${c.id}: ${status} -> ${rel} (${best.targetPx}px)`);
    ledgerAppend({
      kind: "selected", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, attempt: row.attempt, call: row.call,
      status, reasons: row.reasons, output_subdir: OUTPUT_SUBDIR, file: rel, target_px: best.targetPx,
    });
    saveRun();
    return;
  }

  const file = path.relative(T, tilePath(c));
  fs.mkdirSync(path.dirname(tilePath(c)), { recursive: true });
  const prev = state.cells[c.id];
  if (!REMASTER && prev?.file && fs.existsSync(path.join(T, prev.file))) {
    let hist = path.join(T, c.area, "history", `${c.id}__${prev.prompt_version}__${prev.run_id}${prev.attempt ? `__a${prev.attempt}` : ""}.webp`);
    if (fs.existsSync(hist)) hist = hist.replace(/\.webp$/, `__dup${Date.now()}.webp`);
    fs.mkdirSync(path.dirname(hist), { recursive: true });
    fs.renameSync(path.join(T, prev.file), hist);
  }
  await sharp(best.px, { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).webp({ quality: 90 }).toFile(tilePath(c));
  const kept = [];
  if (reroll && !REMASTER) {
    fs.mkdirSync(path.join(T, c.area, "history"), { recursive: true });
    for (const e of evaluated.slice(1)) {
      const name = `${c.id}__${e.cand.row.prompt_version}__${RUN_ID}__a${e.cand.row.attempt}.webp`;
      await sharp(e.px, { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).webp({ quality: 90 }).toFile(path.join(T, c.area, "history", name));
      kept.push(`${c.area}/history/${name}`);
    }
  }
  const r = renders.get(c.id);
  const seam = row.seam || { neighbours: [], mad_before: null, mad_after: null, tone_mad_before: null, tone_mad_after: null };
  state.cells[c.id] = {
    i: c.i, j: c.j, area: c.area, issue: c.issue, status, file,
    prompt_version: row.prompt_version, prompt_sha256: row.prompt_sha256, reference_sha256: row.reference_sha256, model: row.model,
    request_id: row.request_id, cost_usd: round((candidates.get(c.id) || []).reduce((s, x) => s + (x.row.cost_usd || 0), 0)),
    attempts: (candidates.get(c.id) || []).length, reasons: row.reasons,
    checks: row.checks, seam, tone: best.corrections, tone_version: TONE_VERSION,
    render: {
      seconds: r.seconds, google_requests: r.googleRequests, min_geometric_error_m: r.minGeometricErrorM, max_sse: MAX_SSE,
      background_share: r.backgroundShare ?? null,
    },
    zdr_confirmed: ZDR, run_id: RUN_ID, attempt: row.attempt, updated: new Date().toISOString(),
    review: null,
  };
  outcome[status].push(c.id);
  log(`${c.id}: ${status}, ${state.cells[c.id].attempts} attempt(s), seam MAD ${seam.mad_before} -> ${seam.mad_after}, tone MAD ${seam.tone_mad_before} -> ${seam.tone_mad_after}`);
  ledgerAppend({
    kind: "selected", ts: new Date().toISOString(), run_id: RUN_ID, cell: c.id, attempt: row.attempt, call: row.call,
    status, reasons: row.reasons, seam, tone: best.corrections, reroll, kept_candidates: kept,
  });
  saveRun();
}
