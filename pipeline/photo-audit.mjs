// Photo audit (#149): every drawn cell against real imagery. No xAI call at all.
//
// For each cell, inside the job only (ADR-001 amendment, 2026-11-29):
//  1. the Google 3D render of the cell, with the same grid camera and SSE as generation
//     (render.mjs), written to WORK_DIR/raw, read once and deleted right after;
//  2. optionally Google 2D satellite tiles over the cell's ground footprint (satellite.mjs),
//     held in memory only, reprojected to our image plane at h = 0;
//  3. OSM water (osmwater.mjs) and OSM roads (roads.json), free.
// The stored stitched core (tiles/stitched/<area>/<cell>.webp) is compared with them
// (photometrics.mjs). Only numbers are written: tiles/qa/photo-audit.json, a ranked
// tiles/qa/photo-audit.md with crops of our stylized core and OSM only, and a run record in
// tiles/runs/<run>.json so the cumulative Google cap (budget.mjs) counts this spend.
//
//   node photo-audit.mjs --plan    free: the cells and the caps; no Google call
//   node photo-audit.mjs           PAID (Google only): from the "Audit tiles against
//                                  photos" workflow, manual dispatch
//   PHOTO_AUDIT_MOCK=1 node photo-audit.mjs   free self-test: the "render" is made from the
//                                  stylized core itself and the "satellite" from the cores
//
// Caps (clamped so env cannot raise them):
//   MAX_GOOGLE_REQUESTS     3D tile requests per run (runaway guard, $0 each)     (<= 60000)
//   MAX_2D_TILE_REQUESTS    2D satellite tile requests per run (billed)           (<= 5000)
//   GOOGLE_TASK_BUDGET_USD  cumulative Google estimate over all runs (budget.mjs) (<= 325)
//   BATCH_SIZE              cells per browser session (one root request each)     (<= 30)
//   MAX_CELLS               cells per run                                         (<= 300)
//   RUN_DEADLINE_MIN        no new render after this many minutes                 (<= 130)
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX, FRAME_PX, lonlatToPx, cellId } from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { seaBinary, riverBinary, OSM_ATTRIBUTION } from "./osmwater.mjs";
import { prepareWater, waterBinary } from "./river.mjs";
import { downscale, downscaleMask, comparePhoto, scoreMetrics, suggestThresholds } from "./photometrics.mjs";
import { satelliteClient, warpSatellite, mercToLonLat } from "./satellite.mjs";
import { googlePrices, googleSpend, loadRunRecords } from "./budget.mjs";

export const PHOTO_AUDIT_VERSION = "photo-audit-v2";
const here = path.dirname(fileURLToPath(import.meta.url));
export const CONFIG = JSON.parse(fs.readFileSync(path.join(here, "photo-audit.config.json"), "utf8"));
const C = CELL_PX, H = C / 2, M = (FRAME_PX - CELL_PX) / 2; // 896, 448, 64

// ---------------- OSM inputs of a core ----------------
let ROADS = null;
const roads = () => (ROADS ??= prepareWater([], JSON.parse(fs.readFileSync(path.join(here, "roads.json"), "utf8")).lines_px));
/** OSM water and roads of the core of (i, j), as shares per analysis px, plus full-res masks for crops. */
export function osmCore(i, j, f = CONFIG.analysis.downscale) {
  const X0 = i * C - H, Y0 = j * C - H;
  const sea = seaBinary(X0, Y0, C, C), riv = riverBinary(X0, Y0, C, { lines: true }), road = waterBinary(X0, Y0, C, roads());
  const water = new Uint8Array(C * C);
  for (let q = 0; q < C * C; q++) water[q] = sea[q] | riv[q];
  return { water, road, waterA: downscaleMask(water, C, f), roadA: downscaleMask(road, C, f) };
}

/** The analysis image of a 896 px core (raw RGB). */
export const coreAnalysis = (rgb, f = CONFIG.analysis.downscale) => downscale(rgb, C, f);
/** The analysis image of the core of a 1024 px frame (raw RGB). */
export const frameCoreAnalysis = (rgb, f = CONFIG.analysis.downscale) => downscale(rgb, C, f, M, M, FRAME_PX, FRAME_PX);

/** Terracotta, red or orange roofs, the way the style draws houses (not sand, soil or kiosks' umbrellas in bulk). */
export const isRoof = (r, g, b) => r > 140 && r - g > 45 && r - b > 70 && g > 40;
/**
 * Houses vs OSM roads (#149, #178): share of roof pixels in our core and of OSM road pixels.
 * Many roofs where OSM has no road at all is how invented settlements showed (27 confirmed,
 * structure ~0 against the photo). Free: our pixels and OSM only.
 */
export function settlement(core, road) {
  let roof = 0, n = 0, r = 0;
  for (let y = 0; y < C; y += 4) for (let x = 0; x < C; x += 4) {
    const p = (y * C + x) * 3;
    n++;
    if (isRoof(core[p], core[p + 1], core[p + 2])) roof++;
    if (road[y * C + x]) r++;
  }
  return { roofs: +(roof / n).toFixed(4), road: +(r / n).toFixed(4) };
}

/** Audit one cell: metrics, score and reasons. `render` is a 1024 px frame (raw RGB). */
export function auditCell({ i, j, core, render, background, sat = null, osm = osmCore(i, j), cfg = CONFIG }) {
  const A = C / cfg.analysis.downscale;
  const m = comparePhoto({ render: frameCoreAnalysis(render), drawing: coreAnalysis(core), A, cfg, background, sat: sat?.img ?? null, satValid: sat?.valid ?? null, roads: osm.roadA });
  let osmWater = 0;
  for (const v of osm.waterA) osmWater += v;
  m.osm_water_share = +(osmWater / (A * A)).toFixed(3);
  m.settlement = settlement(core, osm.road);
  return { metrics: m, ...scoreMetrics(m, cfg) };
}

/** Crop for the report: our core | the same with OSM water edge (cyan) and OSM roads (yellow). Never Google pixels. */
export async function photoCrop(core, osm, size = 448) {
  const o = Buffer.from(core);
  for (let p = 0; p < C * C; p++) {
    const x = p % C, y = (p / C) | 0;
    if (osm.road[p]) for (let c = 0; c < 3; c++) o[p * 3 + c] = Math.round(o[p * 3 + c] * 0.5 + [255, 220, 0][c] * 0.5);
    if (x > 0 && y > 0 && (osm.water[p] !== osm.water[p - 1] || osm.water[p] !== osm.water[p - C])) { o[p * 3] = 0; o[p * 3 + 1] = 229; o[p * 3 + 2] = 255; }
  }
  const a = await sharp(core, { raw: { width: C, height: C, channels: 3 } }).resize(size, size).png().toBuffer();
  const b = await sharp(o, { raw: { width: C, height: C, channels: 3 } }).resize(size, size).png().toBuffer();
  return sharp({ create: { width: 2 * size + 6, height: size, channels: 3, background: "#ffffff" } })
    .composite([{ input: a, left: 0, top: 0 }, { input: b, left: size + 6, top: 0 }]).jpeg({ quality: 80 });
}

// ---------------- mock mode (free self-test) ----------------
/**
 * A stand-in for render.mjs: the frame is the stored stylized core (and its neighbours'
 * cores around it), shifted by MOCK_SHIFT px and turned photo-like (desaturated, noisy), so
 * the whole path runs with no Google call. It counts like a real session.
 */
export function mockRenderer({ loadCore, requestCap, shift = [8, -4], background = [42, 93, 110] }) {
  const counts = { requests: 0, rootRequests: 1, aborted: 0 };
  let seed = 1;
  const rnd = () => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed / 0x7fffffff; };
  return {
    counts,
    async render(i, j, file) {
      counts.requests += 50;
      const out = Buffer.alloc(FRAME_PX * FRAME_PX * 3);
      for (let p = 0; p < FRAME_PX * FRAME_PX; p++) out.set(background, p * 3);
      for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
        const core = await loadCore(i + di, j + dj);
        if (!core) continue;
        for (let y = 0; y < C; y++) {
          const fy = M + dj * C + y + shift[1];
          if (fy < 0 || fy >= FRAME_PX) continue;
          for (let x = 0; x < C; x++) {
            const fx = M + di * C + x + shift[0];
            if (fx < 0 || fx >= FRAME_PX) continue;
            const q = (y * C + x) * 3, o = (fy * FRAME_PX + fx) * 3;
            const l = 0.299 * core[q] + 0.587 * core[q + 1] + 0.114 * core[q + 2], n = (rnd() - 0.5) * 10;
            for (let c = 0; c < 3; c++) out[o + c] = Math.max(0, Math.min(255, Math.round(core[q + c] * 0.8 + l * 0.2 + n)));
          }
        }
      }
      await sharp(out, { raw: { width: FRAME_PX, height: FRAME_PX, channels: 3 } }).jpeg({ quality: 92 }).toFile(file);
      return { seconds: 0, googleRequests: 50, minGeometricErrorM: 2, incomplete: counts.requests > requestCap, overCap: counts.requests > requestCap, timedOut: false, tilesFailed: 0, backgroundShare: 0 };
    },
    async close() {},
  };
}
/** Mock satellite tile: sampled from the stylized cores at h = 0 through the real projection. */
export function mockSatTile(loadCore) {
  return async (z, tx, ty) => {
    const px = Buffer.alloc(256 * 256 * 3, 128);
    for (let y = 0; y < 256; y += 1) for (let x = 0; x < 256; x += 1) {
      const [lon, lat] = mercToLonLat(tx * 256 + x + 0.5, ty * 256 + y + 0.5, z);
      const [X, Y] = lonlatToPx(lon, lat, 0);
      const i = Math.floor(X / C + 0.5), j = Math.floor(Y / C + 0.5);
      const core = await loadCore(i, j);
      if (!core) continue;
      const cx = Math.min(C - 1, Math.max(0, Math.floor(X - (i * C - H)))), cy = Math.min(C - 1, Math.max(0, Math.floor(Y - (j * C - H))));
      const q = (cy * C + cx) * 3;
      px[(y * 256 + x) * 3] = core[q]; px[(y * 256 + x) * 3 + 1] = core[q + 1]; px[(y * 256 + x) * 3 + 2] = core[q + 2];
    }
    return px;
  };
}

// ---------------- CLI ----------------
async function main() {
  const PLAN = process.argv.includes("--plan");
  const MOCK = process.env.PHOTO_AUDIT_MOCK === "1";
  const CALIBRATE = process.env.CALIBRATE === "1";
  const num = (name, def, max) => {
    const v = Number(process.env[name] ?? def);
    if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
    return max === undefined ? v : Math.min(v, max);
  };
  const BATCH_SIZE = Math.max(1, Math.floor(num("BATCH_SIZE", 30, 30)));
  const MAX_CELLS = Math.floor(num("MAX_CELLS", 30, 300));
  const MAX_GOOGLE_REQUESTS = Math.floor(num("MAX_GOOGLE_REQUESTS", 15000, 60000));
  const MAX_2D = Math.floor(num("MAX_2D_TILE_REQUESTS", 1500, 5000));
  const SATELLITE = process.env.SATELLITE !== "0";
  const MAX_SSE = num("MAX_SSE", 8, 64);
  const RUN_DEADLINE_MIN = num("RUN_DEADLINE_MIN", 100, 130);
  const MIN_REQUESTS_PER_CELL = Math.floor(num("MIN_REQUESTS_PER_CELL", 600));
  const REAUDIT = process.env.REAUDIT === "1";
  const CROP_TOP = Math.floor(num("AUDIT_CROPS", 40, 200));
  const CROP_MAX = 400; // suspects are reviewed by eye, so each needs a crop (about 120 KB on the tiles branch)
  const PRICES = googlePrices();
  const RUN_ID = process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}` : `local-${Date.now()}`;
  const RUN_URL = process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}` : null;
  const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(here, "..", "tiles-out"));
  const WORK_DIR = path.resolve(process.env.WORK_DIR || path.join(here, "..", ".work"));
  const T = path.join(TILES_DIR, "tiles"), QA = path.join(T, "qa"), CROPS = path.join(QA, "photo-audit"), RUNS = path.join(T, "runs");
  const KEY = process.env.GOOGLE_MAPS_API_KEY || "";
  const mask = (s) => (KEY ? String(s).split(KEY).join("***") : String(s));
  const log = (...a) => console.log(mask(a.join(" ")));
  if (process.env.XAI_API_KEY) log("note: XAI_API_KEY is set but the photo audit never calls xAI");

  // ---------- what to audit ----------
  const index = JSON.parse(fs.readFileSync(path.join(T, "stitched", "index.json"), "utf8"));
  const outPath = path.join(QA, "photo-audit.json");
  const prev = fs.existsSync(outPath) ? JSON.parse(fs.readFileSync(outPath, "utf8")) : { cells: {}, runs: [] };
  const order = buildOrder(loadCells());
  const coreFile = (id) => (index.cells[id] ? path.join(T, "stitched", index.cells[id].file) : null);
  const coreSha = (id) => crypto.createHash("sha256").update(fs.readFileSync(coreFile(id))).digest("hex");
  const cellsInput = (process.env.CELLS || "").split(/[\s,]+/).filter(Boolean);
  const areas = (process.env.AREAS || "all").split(/[\s,]+/).filter(Boolean);
  let batch;
  const extra = new Map(); // calibration: id -> [{ file, kind, why }]
  if (CALIBRATE) {
    const ids = new Set(CONFIG.calibration.good);
    for (const b of CONFIG.calibration.bad) {
      if (!fs.existsSync(path.join(T, b.file))) { log(`calibration: ${b.file} not found; skipped`); continue; }
      ids.add(b.cell);
      extra.set(b.cell, [...(extra.get(b.cell) || []), { ...b, kind: "bad" }]);
    }
    batch = order.filter((c) => ids.has(c.id) && index.cells[c.id]);
  } else if (cellsInput.length) {
    for (const id of cellsInput) if (!index.cells[id]) throw new Error(`no stitched core for ${id}`);
    batch = order.filter((c) => cellsInput.includes(c.id));
  } else {
    const done = (c) => {
      const r = prev.cells[c.id];
      return r && r.version === PHOTO_AUDIT_VERSION && r.core_sha256 === coreSha(c.id) && !r.error;
    };
    batch = order.filter((c) => index.cells[c.id] && (areas.includes("all") || areas.includes(c.area)) && (REAUDIT || !done(c)));
    // never-audited cells first, then those whose core changed (each group in tile order): a
    // restitch changes every core, and re-auditing the seed area first kept coverage from
    // growing past it (run 46267432295 re-audited Centro)
    const never = (c) => !prev.cells[c.id];
    batch = [...batch.filter(never), ...batch.filter((c) => !never(c))];
  }
  batch = batch.slice(0, MAX_CELLS);
  const runs = loadRunRecords(RUNS, RUN_ID);
  const spent = googleSpend(runs, PRICES);
  const left = PRICES.budgetUsd - spent.usd;
  const sessions = Math.ceil(batch.length / BATCH_SIZE);
  // the 2D cap also fits what is left of the cumulative budget after this run's sessions
  const cap2d = !SATELLITE ? 0 : Math.max(0, Math.min(MAX_2D, Math.floor((left - sessions * PRICES.perRoot) / PRICES.per2dTile)));
  const runCap = left >= PRICES.perRoot ? MAX_GOOGLE_REQUESTS : 0;
  log(`Photo audit ${PHOTO_AUDIT_VERSION}${MOCK ? " (MOCK: no Google call)" : ""}${CALIBRATE ? " (calibration set)" : ""}; config ${CONFIG.version}`);
  log(`Cells (${batch.length}, ${sessions} session(s) of up to ${BATCH_SIZE}): ${batch.map((c) => c.id).join(" ") || "(none)"}`);
  log(`Caps: ${runCap} 3D tile requests, ${cap2d} 2D satellite tile requests (satellite ${SATELLITE ? "on" : "off"}), deadline ${RUN_DEADLINE_MIN} min, SSE ${MAX_SSE}; ` +
    `Google so far $${spent.usd.toFixed(3)} est. of $${PRICES.budgetUsd} (${spent.roots} root requests, ${spent.tiles2d} 2D tiles); no xAI`);
  if (PLAN) return;
  // nothing new to audit: still re-score the stored metrics, so a threshold change in the
  // config reaches every cell without a single Google call
  const RESCORE = !batch.length;
  if (RESCORE && !Object.keys(prev.cells).length) { log("Nothing to audit."); return; }
  if (RESCORE) log("Nothing to audit: re-scoring the stored metrics with the current config (no Google call).");
  if (!RESCORE && runCap < MIN_REQUESTS_PER_CELL) { log("Google task budget reached; not rendering. Needs an owner decision."); process.exitCode = 1; return; }
  if (!RESCORE && !MOCK && !KEY) { console.error("GOOGLE_MAPS_API_KEY is required"); process.exitCode = 1; return; }

  // ---------- run ----------
  const RAW = path.join(WORK_DIR, "raw-audit");
  fs.mkdirSync(RAW, { recursive: true });
  fs.mkdirSync(CROPS, { recursive: true });
  const started = new Date().toISOString();
  const coreCache = new Map();
  const loadCore = async (i, j) => {
    const id = cellId(i, j);
    if (coreCache.has(id)) return coreCache.get(id);
    const f = coreFile(id);
    const v = f && fs.existsSync(f) ? await sharp(f).removeAlpha().raw().toBuffer() : null;
    coreCache.set(id, v);
    if (coreCache.size > 64) coreCache.delete(coreCache.keys().next().value);
    return v;
  };
  const sat = SATELLITE && cap2d > 0 ? satelliteClient({ key: KEY, cap: cap2d, log, mockTile: MOCK ? mockSatTile(loadCore) : null }) : null;
  const g3 = { requests: 0, rootRequests: 0, aborted: 0 };
  const outcome = { audited: [], failed: [] };
  let stopReason = null, renderer = null, inSession = 0;
  const rows = {};
  const samples = { good: [], bad: [] };
  const bg = [1, 3, 5].map((k) => parseInt((process.env.RENDER_BACKGROUND || "#2a5d6e").slice(k, k + 2), 16));
  const saveRun = (finished = null) => {
    const live = renderer?.counts || { requests: 0, rootRequests: 0, aborted: 0 };
    const g = { requests: g3.requests + live.requests, root_requests: g3.rootRequests + live.rootRequests, aborted: g3.aborted + live.aborted };
    const tiles2d = sat?.counts.tiles || 0;
    const row = {
      run_id: RUN_ID, url: RUN_URL, started, finished, area: "photo-audit", kind: "photo-audit", version: PHOTO_AUDIT_VERSION, mock: MOCK,
      batch: batch.map((c) => c.id), ...outcome, stop_reason: stopReason,
      xai: { calls: 0, images: 0, cost_usd: 0, cap: 0 },
      google: { ...g, cap: runCap, max_sse: MAX_SSE, tiles_2d: tiles2d, sessions_2d: sat?.counts.sessions || 0, aborted_2d: sat?.counts.aborted || 0,
        failed_2d: sat?.counts.failed || 0, cap_2d: cap2d, est_usd: +(g.root_requests * PRICES.perRoot + tiles2d * PRICES.per2dTile).toFixed(4) },
    };
    fs.mkdirSync(RUNS, { recursive: true });
    fs.writeFileSync(path.join(RUNS, `${RUN_ID}.json`), mask(JSON.stringify(row, null, 1)) + "\n");
    return row;
  };
  const closeSession = async () => {
    if (!renderer) return;
    g3.requests += renderer.counts.requests; g3.rootRequests += renderer.counts.rootRequests; g3.aborted += renderer.counts.aborted;
    await renderer.close();
    renderer = null; inSession = 0;
  };
  const deadline = Date.now() + RUN_DEADLINE_MIN * 60000;
  try {
    const { startRenderer } = MOCK ? { startRenderer: async (o) => mockRenderer({ ...o, loadCore }) } : await import("./render.mjs");
    for (const c of RESCORE ? [] : batch) {
      const used = g3.requests + (renderer?.counts.requests || 0);
      if (runCap - used < MIN_REQUESTS_PER_CELL) { stopReason = "Google request cap"; break; }
      if (Date.now() > deadline) { stopReason = "run deadline"; break; }
      if (renderer && inSession >= BATCH_SIZE) await closeSession();
      if (!renderer) {
        if (PRICES.budgetUsd - spent.usd - (g3.rootRequests + 1) * PRICES.perRoot - (sat?.counts.tiles || 0) * PRICES.per2dTile < 0) { stopReason = "Google task budget"; break; }
        renderer = await startRenderer({ key: KEY, maxSse: MAX_SSE, requestCap: runCap - used, log });
      }
      inSession++;
      const file = path.join(RAW, `${c.id}.jpg`);
      let r, render;
      try {
        r = await renderer.render(c.i, c.j, file);
        render = await sharp(file).removeAlpha().resize(FRAME_PX, FRAME_PX, { fit: "fill" }).raw().toBuffer();
      } catch (e) {
        log(`${c.id}: render failed: ${mask(e?.message || e).slice(0, 300)}`);
        outcome.failed.push(c.id); stopReason = "render error"; break;
      } finally {
        fs.rmSync(file, { force: true }); // the raw render lives only as long as this cell's analysis
        saveRun();
      }
      if (r.incomplete) {
        outcome.failed.push(c.id);
        rows[c.id] = { id: c.id, i: c.i, j: c.j, area: c.area, version: PHOTO_AUDIT_VERSION, run_id: RUN_ID, audited: new Date().toISOString(), error: "render incomplete" };
        log(`${c.id}: render INCOMPLETE (${r.tilesFailed} failed tiles${r.overCap ? ", over the cap" : ""})`);
        if (r.overCap) { stopReason = "Google request cap"; break; }
        if (r.tilesFailed >= 3) { stopReason = `Google refused ${r.tilesFailed} tile request(s)`; break; }
        continue;
      }
      try {
        const osm = osmCore(c.i, c.j);
        const A = C / CONFIG.analysis.downscale;
        const s = sat && !sat.disabled ? await warpSatellite(c.i, c.j, A, CONFIG.analysis.downscale, CONFIG.satellite.zoom, sat.tile) : null;
        const core = await loadCore(c.i, c.j);
        const res = auditCell({ i: c.i, j: c.j, core, render, background: bg, sat: s, osm });
        const e = index.cells[c.id];
        rows[c.id] = { id: c.id, i: c.i, j: c.j, area: c.area, version: PHOTO_AUDIT_VERSION, run_id: RUN_ID, audited: new Date().toISOString(),
          core_sha256: coreSha(c.id), prompt_version: e.prompt_version ?? null, procedural_sea: !!e.procedural_sea, status: e.status ?? null,
          render: { google_requests: r.googleRequests, min_geometric_error_m: r.minGeometricErrorM ?? null, background_share: r.backgroundShare ?? null, max_sse: MAX_SSE },
          satellite_used: !!s, ...res };
        outcome.audited.push(c.id);
        log(`${c.id}: score ${res.score} structure ${res.metrics.structure} shift ${res.metrics.shift_px} land/water ${res.metrics.land_water} classes ${res.metrics.class_agreement} ` +
          `invented ${res.metrics.invented} missing ${res.metrics.missing} dark ${res.metrics.dark}${s ? ` sat l/w ${res.metrics.satellite.land_water} veg ${res.metrics.satellite.vegetation}` : ""} ${res.reasons.join(",") || "ok"}`);
        if (CALIBRATE) {
          if (CONFIG.calibration.good.includes(c.id)) samples.good.push({ cell: c.id, file: e.file, metrics: res.metrics, score: res.score });
          for (const b of extra.get(c.id) || []) {
            const fr = await sharp(path.join(T, b.file)).removeAlpha().resize(FRAME_PX, FRAME_PX, { fit: "fill" }).raw().toBuffer();
            // a kept candidate is a whole frame: its core is the middle 896 px
            const cand = Buffer.alloc(C * C * 3);
            for (let y = 0; y < C; y++) fr.copy(cand, y * C * 3, ((y + M) * FRAME_PX + M) * 3, ((y + M) * FRAME_PX + M + C) * 3);
            const rb = auditCell({ i: c.i, j: c.j, core: cand, render, background: bg, sat: s, osm });
            samples.bad.push({ cell: c.id, file: b.file, why: b.why, metrics: rb.metrics, score: rb.score, reasons: rb.reasons });
            log(`  calibration bad ${b.file}: score ${rb.score} ${rb.reasons.join(",") || "no reason"}`);
          }
        }
      } catch (e) {
        log(`${c.id}: audit failed: ${mask(e?.stack || e).slice(0, 300)}`);
        outcome.failed.push(c.id);
      }
      render = null;
      saveRun();
    }
  } catch (e) {
    console.error(`FAILED: ${mask(e?.stack || e)}`);
    process.exitCode = 1;
  } finally {
    await closeSession().catch(() => {});
    sat?.clear();
    fs.rmSync(RAW, { recursive: true, force: true });
  }
  const runRow = RESCORE ? null : saveRun(new Date().toISOString());

  // ---------- outputs: numbers, and crops of our drawing and OSM only ----------
  const cells = { ...prev.cells, ...rows };
  // scores and reasons are a pure function of the stored metrics: re-score every row with the
  // current config, so a threshold change applies to the whole map without re-rendering
  for (const r of Object.values(cells)) if (!r.error && r.metrics) Object.assign(r, scoreMetrics(r.metrics, CONFIG), { config: CONFIG.version });
  const all = Object.values(cells).filter((r) => !r.error).sort((a, b) => b.score - a.score || a.id.localeCompare(b.id));
  const reasonsCount = {};
  for (const r of all) for (const k of r.reasons) reasonsCount[k] = (reasonsCount[k] || 0) + 1;
  const out = {
    version: PHOTO_AUDIT_VERSION, updated: new Date().toISOString(), config: CONFIG.version,
    rule: "ADR-001 amendment (#149): Google imagery is used only inside the audit job; only these numbers are stored.",
    thresholds: CONFIG.thresholds, weights: CONFIG.weights,
    attribution: `Compared with: 3D base data and 2D satellite: Google (transient, never stored). Roads and water: ${OSM_ATTRIBUTION}.`,
    totals: { cells: all.length, suspect: all.filter((r) => r.suspect).length, errors: Object.values(cells).filter((r) => r.error).length, by_reason: reasonsCount },
    runs: [...(prev.runs || []).filter((r) => r.run_id !== RUN_ID), ...(runRow ? [{ run_id: RUN_ID, url: RUN_URL, started, finished: runRow.finished, mock: MOCK, calibrate: CALIBRATE,
      audited: outcome.audited.length, failed: outcome.failed.length, stop_reason: stopReason, google: runRow.google }] : [])],
    cells: Object.fromEntries(Object.entries(cells).sort(([a], [b]) => a.localeCompare(b, "en", { numeric: true }))),
  };
  fs.mkdirSync(QA, { recursive: true });
  fs.writeFileSync(outPath, JSON.stringify(out, null, 1) + "\n");
  // crops: the worst CROP_TOP, the cells asked for by name and audited in this run (kept until the
  // next run, so redraws that pass can be reviewed by eye), plus every suspect up to CROP_MAX
  const cropIds = new Set(all.slice(0, CROP_TOP).map((r) => r.id));
  // suspects accepted by eye need no crop any more: the room goes to those not reviewed yet
  let accepted = new Set();
  try { accepted = new Set(Object.entries(JSON.parse(fs.readFileSync(path.join(T, "coverage.json"), "utf8")).cells).filter(([, c]) => c.review?.mark === "accept").map(([id]) => id)); } catch { /* no tracker (tests) */ }
  for (const r of all) if (r.suspect && !accepted.has(r.id) && cropIds.size < CROP_MAX) cropIds.add(r.id);
  for (const id of cellsInput) if (rows[id] && cells[id]) cropIds.add(id);
  for (const f of fs.readdirSync(CROPS)) if (f.endsWith(".jpg") && !cropIds.has(f.slice(0, -4))) fs.rmSync(path.join(CROPS, f));
  for (const id of cropIds) {
    const r = cells[id], f = path.join(CROPS, `${id}.jpg`);
    if (fs.existsSync(f) && !rows[id]) continue; // unchanged since its crop was drawn
    const core = await loadCore(r.i, r.j);
    if (core) await (await photoCrop(core, osmCore(r.i, r.j))).toFile(f);
  }
  fs.writeFileSync(path.join(QA, "photo-audit.md"), reportMd(out, all, cropIds));
  if (CALIBRATE && !RESCORE) {
    const cal = { version: PHOTO_AUDIT_VERSION, config: CONFIG.version, run_id: RUN_ID, updated: new Date().toISOString(), good: samples.good, bad: samples.bad,
      suggested: suggestThresholds(samples.good, samples.bad, CONFIG) };
    fs.writeFileSync(path.join(QA, "photo-audit-calibration.json"), JSON.stringify(cal, null, 1) + "\n");
    log(`calibration: ${samples.good.length} good, ${samples.bad.length} bad; suggestions in qa/photo-audit-calibration.json`);
  }
  if (!runRow) return;
  const g = runRow.google;
  const summary = [`### Photo audit ${RUN_ID}${MOCK ? " (mock)" : ""}`, "", "| | |", "|---|---|",
    `| Cells | ${batch.length} planned, ${outcome.audited.length} audited, ${outcome.failed.length} failed |`,
    `| Suspect (all audited cells) | ${out.totals.suspect} of ${out.totals.cells} |`,
    `| Google 3D | ${g.root_requests} root requests (sessions), ${g.requests} tile requests (cap ${runCap}) |`,
    `| Google 2D satellite | ${g.tiles_2d} tile requests (cap ${cap2d}), ${g.sessions_2d} session(s), ${g.failed_2d} failed |`,
    `| Google est. this run | $${g.est_usd.toFixed(3)}; task total $${(spent.usd + g.est_usd).toFixed(3)} of $${PRICES.budgetUsd} |`,
    "| xAI | 0 calls |", `| Stop reason | ${stopReason || "-"} |`, ""].join("\n");
  log(summary);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary + "\n");
}

const pct = (v) => (v === null || v === undefined ? "-" : `${(100 * v).toFixed(1)} %`);
const n2 = (v) => (v === null || v === undefined ? "-" : v.toFixed(2));
function reportMd(out, all, cropIds) {
  const md = ["# Photo audit: every cell against real imagery (#149)", "",
    `Updated ${out.updated}. ${out.totals.cells} cells scored, **${out.totals.suspect} suspect**${out.totals.errors ? `, ${out.totals.errors} not scored (render incomplete)` : ""}. Reasons: ${Object.entries(out.totals.by_reason).map(([k, v]) => `${k.replace(/_/g, " ")} ${v}`).join(", ") || "none"}.`, "",
    "Each stitched core is compared, inside the audit job only, with the Google 3D render of the same cell (same grid camera as generation) and with Google 2D satellite reprojected to our view at ground level; then with OpenStreetMap roads and water. The Google images are never stored or shown: this page has numbers, and crops of **our drawing and OSM only** (left the core; right the same with the OSM shoreline in cyan and OSM roads in yellow).", "",
    "- **structure**: edge correlation with the render after the best shift (shift in px); **orientation**: agreement of edge directions;",
    "- **land/water**: share of 8 m blocks where the drawing and the render agree on water vs land; **classes**: agreement of vegetation, built-up, sand and water shares;",
    "- **invented**: built-up structure drawn where the photo is forest, water or field; **missing**: the reverse; **dark**: black blotches where the photo is not dark;",
    "- **roads**: share of OSM road pixels that look like a road (drawing / render); **sat**: land/water and vegetation agreement with the satellite (blocks dense with edges, where buildings lean, count less).",
    `Score: ${Object.entries(out.weights).map(([k, w]) => `${w} ${k.replace(/_/g, " ")}`).join(" + ")} (deficits). Thresholds: photo-audit.config.json.`, "",
    "## Worst first", "",
    "| # | Cell | Area | Score | Structure | Shift | Land/water | Classes | Invented | Missing | Dark | Roads d/r | Sat l/w | Sat veg | Reasons | Crop |",
    "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"];
  all.forEach((r, k) => {
    const m = r.metrics;
    md.push(`| ${k + 1} | ${r.id} | ${r.area} | ${r.score.toFixed(3)} | ${n2(m.structure)} | ${m.shift_px.join(",")} | ${pct(m.land_water)} | ${pct(m.class_agreement)} | ${pct(m.invented)} | ${pct(m.missing)} | ${pct(m.dark)} | ${m.roads?.drawing == null ? "-" : `${n2(m.roads.drawing)}/${n2(m.roads.render)}`} | ${pct(m.satellite?.land_water)} | ${pct(m.satellite?.vegetation)} | ${r.reasons.join(", ") || "-"} | ${cropIds.has(r.id) ? `[crop](photo-audit/${r.id}.jpg)` : ""} |`);
  });
  md.push("", "## Crops of suspect cells", "");
  for (const r of all) if (r.suspect && cropIds.has(r.id)) md.push(`### ${r.id} (${r.reasons.join(", ")})`, "", `![${r.id}](photo-audit/${r.id}.jpg)`, "");
  md.push("## Runs", "", "| Run | Audited | Failed | 3D roots | 2D tiles | Est. $ | Stop |", "|---|---|---|---|---|---|---|");
  for (const r of out.runs) md.push(`| ${r.url ? `[${r.run_id}](${r.url})` : r.run_id}${r.mock ? " (mock)" : ""} | ${r.audited} | ${r.failed} | ${r.google.root_requests} | ${r.google.tiles_2d} | ${r.google.est_usd.toFixed(3)} | ${r.stop_reason || "-"} |`);
  md.push("", `Attribution: 3D base data: Google. Image models: xAI Grok Imagine, Google Gemini. ${out.attribution}`, "");
  return md.join("\n");
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
