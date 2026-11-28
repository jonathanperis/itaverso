// Render Google Photorealistic 3D Tiles over a list of areas with an orthographic
// 45° camera and save square screenshots (2048x2048 by default). Usage:
//   GOOGLE_MAPS_API_KEY=... node render.mjs [outDir] [areaId ...]
// Optional env: AREAS_FILE (default areas.json), MAX_SSE, REQUEST_BUDGET,
// MIN_REMAINING_PER_AREA (skip an area if fewer requests than this are left),
// RENDER_FORMAT (png | jpg). defaults.creditMarginPx in the areas file adds that many
// px below the square so Cesium's credit bar renders on the page but outside the
// saved square (used by the style bake-off, #16).
import { chromium } from "playwright";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const KEY = process.env.GOOGLE_MAPS_API_KEY || "";
if (!KEY) { console.error("GOOGLE_MAPS_API_KEY is empty"); process.exit(1); }
const mask = (s) => String(s).split(KEY).join("***");
const outDir = path.resolve(process.argv[2] || "out");
const only = process.argv.slice(3).concat((process.env.AREAS || "").split(/[ ,]+/).filter(Boolean));
const MAX_SSE = Number(process.env.MAX_SSE || 16);
// Hard cap on Google tile requests for the whole run (billing safety net).
const REQUEST_BUDGET = Number(process.env.REQUEST_BUDGET || 1500);
if (!Number.isInteger(REQUEST_BUDGET) || REQUEST_BUDGET <= 0 || REQUEST_BUDGET > 10000) {
  throw new Error(`REQUEST_BUDGET must be an integer between 1 and 10000, got "${process.env.REQUEST_BUDGET}"`);
}
const MIN_REMAINING = Number(process.env.MIN_REMAINING_PER_AREA || 0);
const FORMAT = process.env.RENDER_FORMAT === "jpg" ? "jpg" : "png";
const TIMEOUT_MS = Number(process.env.AREA_TIMEOUT_MS || 300000);
fs.mkdirSync(outDir, { recursive: true });

const cfg = JSON.parse(fs.readFileSync(path.resolve(here, process.env.AREAS_FILE || "areas.json"), "utf8"));
const SIZE = Number(cfg.defaults.sizePx || 2048);
const MARGIN = Number(cfg.defaults.creditMarginPx || 0);
const areas = cfg.areas
  .filter((a) => only.length === 0 || only.includes(a.id))
  .map((a) => ({ ...cfg.defaults, timeoutMs: TIMEOUT_MS, ...a }));

// Tiny static server: / -> this dir, /cesium/ -> Cesium build.
const cesiumDir = path.join(here, "node_modules", "cesium", "Build", "Cesium");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
  ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".wasm": "application/wasm", ".glb": "model/gltf-binary" };
const server = http.createServer((req, res) => {
  const url = decodeURIComponent(req.url.split("?")[0]);
  const file = url.startsWith("/cesium/")
    ? path.join(cesiumDir, url.slice("/cesium/".length))
    : path.join(here, url === "/" ? "index.html" : url);
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); res.end(); return; }
    res.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" });
    res.end(data);
  });
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({
  headless: true,
  args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader",
    "--ignore-gpu-blocklist", "--enable-webgl"],
});
const page = await browser.newPage({ viewport: { width: SIZE, height: SIZE + MARGIN }, deviceScaleFactor: 1 });
page.on("console", (m) => { if (m.type() === "error" || m.type() === "warning") console.log(`[page ${m.type()}] ${mask(m.text()).slice(0, 400)}`); });
let googleRequests = 0, rootRequests = 0, overBudget = false;
await page.route("https://tile.googleapis.com/**", (route) => {
  if (googleRequests >= REQUEST_BUDGET) { overBudget = true; return route.abort(); }
  googleRequests++;
  if (route.request().url().includes("/v1/3dtiles/root.json")) rootRequests++;
  return route.continue();
});
page.on("pageerror", (e) => console.log(`[pageerror] ${mask(e.message)}`));

const results = [];
try {
  await page.goto(base, { waitUntil: "load" });
  const gl = await page.evaluate(() => {
    const c = document.createElement("canvas").getContext("webgl2");
    if (!c) return "no webgl2";
    const ext = c.getExtension("WEBGL_debug_renderer_info");
    return ext ? c.getParameter(ext.UNMASKED_RENDERER_WEBGL) : c.getParameter(c.RENDERER);
  });
  console.log(`WebGL renderer: ${gl}`);
  await page.evaluate(([k, s]) => window.setup(k, s), [KEY, MAX_SSE]);
  for (const a of areas) {
    console.log(`\n== ${a.id}: ${a.name} (${a.lat}, ${a.lon})`);
    if (REQUEST_BUDGET - googleRequests < MIN_REMAINING) {
      console.log(`Only ${REQUEST_BUDGET - googleRequests} requests left (< ${MIN_REMAINING}); skipping the rest.`);
      break;
    }
    const before = googleRequests;
    const r = await page.evaluate((area) => window.renderArea(area), a);
    r.googleRequests = googleRequests - before;
    const file = path.join(outDir, `${a.id}.${FORMAT}`);
    await page.screenshot({ path: file, timeout: 180000, clip: { x: 0, y: 0, width: SIZE, height: SIZE },
      ...(FORMAT === "jpg" ? { type: "jpeg", quality: 92 } : {}) });
    // A render cut short by the budget or the timeout is marked so later steps skip it.
    r.incomplete = overBudget || r.timedOut;
    const row = { ...a, ...r, file: path.basename(file), maxScreenSpaceError: MAX_SSE };
    delete row.timeoutMs;
    results.push(row);
    console.log(mask(JSON.stringify(r)));
    if (overBudget) { console.log(`Request budget ${REQUEST_BUDGET} reached; stopping.`); break; }
  }
  console.log(`\nTotal tile.googleapis.com requests: ${googleRequests} (root.json: ${rootRequests})`);
} catch (e) {
  console.error(`FAILED: ${mask(e && e.stack || e)}`);
  process.exitCode = 1;
} finally {
  fs.writeFileSync(path.join(outDir, "renders.json"),
    mask(JSON.stringify({ googleRequests, rootRequests, requestBudget: REQUEST_BUDGET, results }, null, 2)) + "\n");
  await browser.close();
  server.close();
}
