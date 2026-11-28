// Style bake-off (#15, #16): send each transient base render through xAI image editing
// with several prompt variants, and log prompts, latency, requests and cost.
//
//   node stylize.mjs <rendersDir> <outDir>            # paid: calls xAI
//   node stylize.mjs --check <rendersDir|-> <outDir>  # free: validate config, print the plan
//
// Caps (enforced here; the run stops before it would exceed them):
//   MAX_IMAGES       xAI images per run (hard ceiling 30)
//   MAX_TOTAL_USD    estimated $ per run, Google worst case + xAI (hard ceiling 5)
//   GOOGLE_USD_PER_1K_WORST  worst-case Google price per 1k tile requests (#2: ~5.2)
// Only stylized images and bakeoff-log.json are written to outDir.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "..", "..");
const args = process.argv.slice(2);
const check = args[0] === "--check";
if (check) args.shift();
const [rendersArg, outArg] = args;
if (!rendersArg || !outArg) { console.error("usage: stylize.mjs [--check] <rendersDir> <outDir>"); process.exit(2); }
const outDir = path.resolve(outArg);

const num = (name, def) => {
  const v = Number(process.env[name] ?? def);
  if (!Number.isFinite(v) || v < 0) throw new Error(`${name} must be a non-negative number`);
  return v;
};
const MAX_IMAGES = Math.min(num("MAX_IMAGES", 20), 30);
const MAX_TOTAL_USD = Math.min(num("MAX_TOTAL_USD", 5), 5);
const GOOGLE_WORST = num("GOOGLE_USD_PER_1K_WORST", 5.2);
const BASE = process.env.XAI_BASE_URL || "https://api.x.ai/v1";
const KEY = process.env.XAI_API_KEY || "";
const mask = (s) => (KEY ? String(s).split(KEY).join("***") : String(s));
// Conservative per-image estimates. List prices (docs.x.ai/developers/pricing, read
// 2026-11-27): grok-imagine-image $0.02, grok-imagine-image-2.0 $0.04 per image. The
// editing guide says edits bill the input image too, at a price we could not find,
// so we budget 2x list. The actual cost comes back in usage.cost_in_usd_ticks.
const EST_USD = { "grok-imagine-image": 0.04, "grok-imagine-image-2.0": 0.08 };
const TICKS_PER_USD = 1e10; // "One USD cent equals 100,000,000 ticks" (API reference)

const cfgPath = path.resolve(here, process.env.RUN_CONFIG || "run.json");
const cfg = JSON.parse(fs.readFileSync(cfgPath, "utf8"));
const views = JSON.parse(fs.readFileSync(path.join(here, "views.json"), "utf8")).areas.map((a) => a.id);
const byId = Object.fromEntries(cfg.variants.map((v) => [v.id, v]));
for (const v of cfg.variants) {
  if (v.promptFrom) v.prompt = byId[v.promptFrom]?.prompt;
  if (!v.prompt) throw new Error(`variant ${v.id} has no prompt`);
  if (!EST_USD[v.model]) throw new Error(`variant ${v.id}: no cost estimate for model ${v.model}`);
  if (v.reference && !fs.existsSync(path.resolve(repo, v.reference))) throw new Error(`variant ${v.id}: missing ${v.reference}`);
  for (const id of v.views || []) if (!views.includes(id)) throw new Error(`variant ${v.id}: unknown view ${id}`);
}

// Which base renders are usable: complete renders listed in renders.json.
for (const id of cfg.renderViews || []) if (!views.includes(id)) throw new Error(`renderViews: unknown view ${id}`);
let renders = { googleRequests: 0, rootRequests: 0, results: (cfg.renderViews || views).map((id) => ({ id, incomplete: false, file: `${id}.jpg` })) };
if (rendersArg !== "-") renders = JSON.parse(fs.readFileSync(path.join(rendersArg, "renders.json"), "utf8"));
const usable = renders.results.filter((r) => !r.incomplete).map((r) => r.id);
const googleWorstUsd = (renders.googleRequests / 1000) * GOOGLE_WORST;

// Build the plan in view order, then variant order, and trim it to the caps.
const plan = [];
for (const id of usable) for (const v of cfg.variants) if (!v.views || v.views.includes(id)) plan.push({ view: id, variant: v });
const kept = [];
let est = googleWorstUsd;
for (const p of plan) {
  if (kept.length >= MAX_IMAGES) break;
  if (est + EST_USD[p.variant.model] > MAX_TOTAL_USD) break;
  est += EST_USD[p.variant.model];
  kept.push(p);
}
console.log(`Google requests ${renders.googleRequests}, worst case $${googleWorstUsd.toFixed(2)}`);
console.log(`Plan: ${kept.length} of ${plan.length} images, estimated total (worst) $${est.toFixed(2)}, caps: ${MAX_IMAGES} images, $${MAX_TOTAL_USD}`);
for (const p of kept) console.log(`  ${p.view} x ${p.variant.id} (${p.variant.model})`);
if (check) process.exit(0);
if (!KEY) { console.error("XAI_API_KEY is empty"); process.exit(1); }

fs.mkdirSync(outDir, { recursive: true });
const dataUrl = (file) => {
  const ext = path.extname(file).toLowerCase();
  const mime = ext === ".png" ? "image/png" : ext === ".webp" ? "image/webp" : "image/jpeg";
  return `data:${mime};base64,${fs.readFileSync(file).toString("base64")}`;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = {
  startedAt: new Date().toISOString(), config: path.relative(repo, cfgPath), endpoint: `${BASE}/images/edits`,
  resolution: cfg.resolution, caps: { MAX_IMAGES, MAX_TOTAL_USD, GOOGLE_USD_PER_1K_WORST: GOOGLE_WORST },
  google: { requests: renders.googleRequests, rootRequests: renders.rootRequests, requestBudget: renders.requestBudget,
    bestCaseUsd: 0, worstCaseUsd: +googleWorstUsd.toFixed(3),
    renders: renders.results.map(({ id, googleRequests, seconds, incomplete, timedOut, minGeometricErrorM, frustumWidth, maxScreenSpaceError, credits }) =>
      ({ id, googleRequests, seconds, incomplete, timedOut, minGeometricErrorM, frustumWidth, maxScreenSpaceError, credits })) },
  seeds: "not supported by the xAI images API (no seed parameter documented)",
  variants: cfg.variants.map(({ id, model, prompt, reference, resolution, views: vs }) => ({ id, model, prompt, reference, resolution, views: vs })),
  calls: [],
};
let images = 0, httpRequests = 0, estXai = 0, actualXai = 0;
const save = () => {
  log.totals = { images, httpRequests, xaiEstimatedUsd: +estXai.toFixed(3), xaiActualUsd: +actualXai.toFixed(4),
    totalWorstCaseUsd: +(googleWorstUsd + Math.max(estXai, actualXai)).toFixed(3),
    totalBestCaseUsd: +actualXai.toFixed(4) };
  fs.writeFileSync(path.join(outDir, "bakeoff-log.json"), mask(JSON.stringify(log, null, 2)) + "\n");
};

for (const p of kept) {
  const v = p.variant;
  const cost = EST_USD[v.model];
  if (images >= MAX_IMAGES || googleWorstUsd + Math.max(estXai, actualXai) + cost > MAX_TOTAL_USD) {
    console.log("Cap reached; stopping."); break;
  }
  const src = path.join(rendersArg, renders.results.find((r) => r.id === p.view).file);
  const resolution = v.resolution || cfg.resolution;
  const body = { model: v.model, prompt: v.prompt, n: 1, response_format: "b64_json", resolution };
  if (v.reference) body.images = [{ url: dataUrl(src) }, { url: dataUrl(path.resolve(repo, v.reference)) }];
  else body.image = { url: dataUrl(src) };
  const row = { view: p.view, variant: v.id, model: v.model, resolution, attempts: 0 };
  const t0 = Date.now();
  let resp, json;
  for (let attempt = 1; attempt <= 2; attempt++) {
    if (httpRequests >= MAX_IMAGES + 5) { row.error = "HTTP request cap reached"; break; }
    httpRequests++; row.attempts = attempt;
    try {
      resp = await fetch(`${BASE}/images/edits`, {
        method: "POST",
        headers: { Authorization: `Bearer ${KEY}`, "Content-Type": "application/json", "User-Agent": "itaverso-research (github.com/jonathanperis)" },
        body: JSON.stringify(body), signal: AbortSignal.timeout(180000),
      });
      json = await resp.json().catch(() => ({}));
      row.status = resp.status;
      if (resp.ok) break;
      row.error = mask(JSON.stringify(json).slice(0, 400));
      if (resp.status !== 429 && resp.status < 500) break;
    } catch (e) { row.error = mask(e.message); }
    await sleep(5000);
  }
  row.latencyMs = Date.now() - t0;
  // Count the image against the estimate even on failure, to stay conservative.
  estXai += cost;
  const d = json?.data?.[0];
  if (resp?.ok && d?.b64_json) {
    delete row.error;
    const ext = (d.mime_type || "image/jpeg").split("/")[1].replace("jpeg", "jpg");
    const file = `${p.view}__${v.id}.${ext}`;
    fs.writeFileSync(path.join(outDir, file), Buffer.from(d.b64_json, "base64"));
    images++;
    row.file = file;
    row.revisedPrompt = d.revised_prompt;
  }
  row.usage = json?.usage;
  const ticks = json?.usage?.cost_in_usd_ticks;
  if (Number.isFinite(ticks)) { row.costUsd = ticks / TICKS_PER_USD; actualXai += row.costUsd; }
  log.calls.push(row);
  console.log(mask(JSON.stringify({ ...row, usage: undefined, revisedPrompt: undefined })));
  save();
  await sleep(1000);
}
log.finishedAt = new Date().toISOString();
save();
console.log(`xAI: ${images} images, ${httpRequests} HTTP requests, estimated $${estXai.toFixed(2)}, actual $${actualXai.toFixed(4)}`);
if (images === 0) process.exitCode = 1;
