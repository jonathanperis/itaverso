// Base render (#33): one headless browser session renders the frames of a batch with
// Cesium + Google Photorealistic 3D Tiles (ADR-001), using the grid camera of #4.
// Raw renders are transient: they are written only to the directory the caller gives
// (the runner temp dir in CI) and the workflow deletes it in an always-run step.
//
// Every request to tile.googleapis.com is counted; past `requestCap` they are aborted,
// and the frame being drawn is marked incomplete so it is never stylized.
import { chromium } from "playwright";
import sharp from "sharp";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { cellCamera, FRAME_PX, UP, enuVecToEcef, ecefToEnu } from "./grid.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const CREDIT_MARGIN = 64; // px below the saved square where Cesium's credit bar is drawn

// Deep-sea colour shown where the 3D Tiles have no mesh (open sea offshore).
export const BACKGROUND = process.env.RENDER_BACKGROUND || "#2a5d6e";
const BG_RGB = [1, 3, 5].map((k) => parseInt(BACKGROUND.slice(k, k + 2), 16));

/** Share of a frame's pixels that are the empty background (no Google mesh). */
async function backgroundShare(file) {
  const { data } = await sharp(file).resize(256, 256).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  let n = 0;
  for (let k = 0; k < data.length; k += 3) {
    if (Math.abs(data[k] - BG_RGB[0]) <= 6 && Math.abs(data[k + 1] - BG_RGB[1]) <= 6 && Math.abs(data[k + 2] - BG_RGB[2]) <= 6) n++;
  }
  return +(n / (data.length / 3)).toFixed(3);
}

export async function startRenderer({
  key,
  maxSse,
  requestCap,
  framePx = FRAME_PX,
  timeoutMs = framePx >= 2048 ? 240000 : 120000,
  recycleEvery = framePx >= 2048 ? 4 : 0,
  depth = false,
  log = console.log,
}) {
  const mask = (s) => String(s).split(key).join("***");
  const cesiumDir = path.join(here, "node_modules", "cesium", "Build", "Cesium");
  const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
    ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".wasm": "application/wasm" };
  const server = http.createServer((req, res) => {
    const url = decodeURIComponent(req.url.split("?")[0]);
    const file = url.startsWith("/cesium/") ? path.join(cesiumDir, url.slice(8)) : path.join(here, "render", url === "/" ? "index.html" : url);
    fs.readFile(file, (err, data) => {
      if (err) { res.writeHead(404); res.end(); return; }
      res.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" });
      res.end(data);
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const browser = await chromium.launch({
    headless: true,
    args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist", "--enable-webgl"],
  });
  const counts = { requests: 0, rootRequests: 0, aborted: 0 };
  let overCap = false, closed = false, lastFailed = 0, rendersOnPage = 0;

  async function openPage() {
    const p = await browser.newPage({ viewport: { width: framePx, height: framePx + CREDIT_MARGIN }, deviceScaleFactor: 1 });
    p.on("console", (m) => { if (m.type() === "error") log(`[page error] ${mask(m.text()).slice(0, 300)}`); });
    p.on("pageerror", (e) => log(`[pageerror] ${mask(e.message).slice(0, 300)}`));
    await p.route("https://tile.googleapis.com/**", (route) => {
      if (counts.requests >= requestCap) { overCap = true; counts.aborted++; return route.abort(); }
      counts.requests++;
      if (route.request().url().includes("/v1/3dtiles/root.json")) counts.rootRequests++;
      return route.continue();
    });
    await p.goto(`http://127.0.0.1:${server.address().port}/`, { waitUntil: "load" });
    await p.evaluate(([k, s, b, d]) => window.setup(k, s, b, { depth: d }), [key, maxSse, BACKGROUND, depth]);
    rendersOnPage = 0;
    lastFailed = 0;
    return p;
  }

  let page = await openPage();
  return {
    counts,
    /**
     * Render cell (i, j) to `file` (JPEG q92 in colour mode, lossless encoded height WebP in
     * depth mode), or any grid camera `cam` (the base layer, #137, uses a wider frustum).
     * Returns metadata; never raw colour pixels.
     */
    async render(i, j, file, cam = cellCamera(i, j)) {
      if (recycleEvery > 0 && rendersOnPage >= recycleEvery) {
        await page.close().catch(() => {});
        page = await openPage();
      }
      rendersOnPage++;
      // The page is framePx + CREDIT_MARGIN tall and the saved square is its top part,
      // so move the camera down the screen by half the margin to centre the cell there.
      const mpp = cam.frustumWidthM / framePx;
      const shift = enuVecToEcef(UP).map((v) => -v * (CREDIT_MARGIN / 2) * mpp);
      const position = cam.position.map((v, k) => v + shift[k]);
      if (depth) {
        const camUpM = ecefToEnu(position)[2];
        await page.evaluate((u) => window.setDepthCamUp(u), camUpM);
      }
      const before = counts.requests, failedBefore = lastFailed;
      const r = await page.evaluate((c) => window.renderCell(c), { ...cam, position, timeoutMs });
      r.googleRequests = counts.requests - before;
      if (depth) {
        const b64 = await page.evaluate((n) => window.readDepthPixels(n), framePx);
        const raw = Buffer.from(b64, "base64");
        let empty = 0;
        for (let k = 0; k < raw.length; k += 4) if (raw[k + 2] === 0) empty++;
        r.backgroundShare = +(empty / (raw.length / 4)).toFixed(3);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        await sharp(raw, { raw: { width: framePx, height: framePx, channels: 4 } }).webp({ lossless: true, effort: 4 }).toFile(file);
      } else {
        await page.screenshot({ path: file, type: "jpeg", quality: 92, clip: { x: 0, y: 0, width: framePx, height: framePx }, timeout: timeoutMs });
        r.backgroundShare = await backgroundShare(file);
      }
      // tiles Google refused or failed in this frame (e.g. the trial credit ran out)
      r.tilesFailed = r.tilesFailedTotal - failedBefore;
      lastFailed = r.tilesFailedTotal;
      r.incomplete = r.tilesFailed > 0 || overCap || r.timedOut || Math.abs(r.dirDot - 1) > 1e-6 || Math.abs(r.upDot - 1) > 1e-6;
      r.overCap = overCap;
      return r;
    },
    async close() {
      if (closed) return;
      closed = true;
      await page.close().catch(() => {});
      await browser.close().catch(() => {});
      server.close();
    },
  };
}
