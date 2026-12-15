// Sharpness benchmark (#164): serves a built dist, opens a fixed set of `?view=` locations in
// headless Chromium at a phone (390 x 844 at 3x) and a desktop (1440 x 900 at 2x) size, waits
// for each view's tiles to settle, screenshots it at full device resolution and scores it:
//
// * lap: variance of the Laplacian (4-neighbour) of the luminance, x 1000 / 255^2. Higher =
//   more fine detail on screen. The standard focus measure.
// * acut: edge acutance, the mean Sobel gradient magnitude (luminance, 0..255 per px) of the
//   10 % strongest-gradient pixels. Higher = steeper edges.
//
// Both are measured on the central 70 % x 70 % of the screen, so the chrome in the corners
// (wordmark, controls, credit line) never counts. Each view runs `--runs` times (default 3)
// and the table shows the median. It also writes, per view and profile, a 100 % crop (a
// 360 x 360 physical-px square from the screen centre) for before / after comparisons.
//
//   node tests/sharpness.mjs <dist> <out-dir> [label] [--runs=3] [--only=phone|desktop]
//        [--tiles=<pyramid dir>] [--query=&lodbias=0.5] [--views=centro,beach]
//
// `--tiles` serves another pyramid as assets/tiles/ (to compare tiler settings on one viewer
// build); `--query` is appended to every view's URL. Writes <out-dir>/<label>.json and
// <out-dir>/<label>-<profile>-<view>.png. Needs `playwright-core` (or `playwright`), `sharp`
// and a Chromium (CHROME_PATH; BENCH_ARGS for its flags).
import { createServer } from 'node:http';
import { readFile, stat, mkdir, writeFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const pw = await import('playwright-core').catch(() => import('playwright'));
const sharp = (await import('sharp')).default;
const args = process.argv.slice(2);
const flag = (k, d) => args.find((a) => a.startsWith(`--${k}=`))?.slice(k.length + 3) ?? d;
const [dist = 'dist', outDir = 'sharpness-out', label = 'run'] = args.filter((a) => !a.startsWith('--'));
const runs = Number(flag('runs', '3'));
const only = flag('only', null);
const tilesDir = flag('tiles', null);
const extra = flag('query', '');
const pick = flag('views', null)?.split(',');
await mkdir(outDir, { recursive: true });

// Pyramid px of the view centre and world px per CSS px (crates/viewer/README.md, `?view=`).
// The scales put each view at a different level and texel-to-pixel ratio on the two profiles.
export const VIEWS = [
  { key: 'centro', what: 'Centro around the Matriz (the home view)', view: '57792,15680,4' },
  { key: 'centro-off', what: 'Centro, home zoom, centre off the pixel grid by half a texel', view: '57793,15681,4' },
  { key: 'centro-close', what: 'Centro, zoomed in (z 8 magnified)', view: '57600,15800,2' },
  { key: 'beach', what: 'Beach front, Praia dos Sonhos', view: '58868,17100,3' },
  { key: 'river', what: 'River and Atlantic Forest edge', view: '56702,10457,6' },
  { key: 'airport', what: 'Airport SDIM', view: '63251,9622,8.5' },
  { key: 'base', what: 'Base layer only, inland north-west', view: '27328,4928,12' },
  { key: 'limit', what: 'Zoom-out limit over Centro', view: '57792,15680,200' },
];
const PROFILES = {
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true },
  desktop: { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, isMobile: false, hasTouch: false },
};
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.wesl': 'text/plain', '.webp': 'image/webp', '.txt': 'text/plain', '.svg': 'image/svg+xml', '.webmanifest': 'application/manifest+json', '.ico': 'image/x-icon' };

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  let file = tilesDir && path.startsWith('/assets/tiles/') ? join(tilesDir, path.slice('/assets/tiles/'.length)) : join(dist, path);
  try {
    if ((await stat(file)).isDirectory()) file = join(file, 'index.html');
    const body = await readFile(file);
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-cache' });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end('not found');
  }
}).listen(0);
const port = server.address().port;

/** Luminance (Rec. 709 on sRGB values) of the central 70 % of a screenshot. */
async function luma(png) {
  const img = sharp(png);
  const { width, height } = await img.metadata();
  const w = Math.round(width * 0.7), h = Math.round(height * 0.7);
  const { data } = await img.extract({ left: Math.round((width - w) / 2), top: Math.round((height - h) / 2), width: w, height: h })
    .removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const y = new Float32Array(w * h);
  for (let i = 0; i < w * h; i++) y[i] = 0.2126 * data[3 * i] + 0.7152 * data[3 * i + 1] + 0.0722 * data[3 * i + 2];
  return { y, w, h };
}

function quickselect(arr, k) {
  let left = 0;
  let right = arr.length - 1;
  while (left < right) {
    const mid = (left + right) >>> 1;
    if (arr[mid] < arr[left]) { const t = arr[left]; arr[left] = arr[mid]; arr[mid] = t; }
    if (arr[right] < arr[left]) { const t = arr[left]; arr[left] = arr[right]; arr[right] = t; }
    if (arr[right] < arr[mid]) { const t = arr[mid]; arr[mid] = arr[right]; arr[right] = t; }
    const pivot = arr[mid];
    // 3-way partition handles large flat regions (many zeros) in strict O(N).
    let lt = left, i = left, gt = right;
    while (i <= gt) {
      const v = arr[i];
      if (v < pivot) {
        arr[i] = arr[lt]; arr[lt] = v;
        lt++; i++;
      } else if (v > pivot) {
        arr[i] = arr[gt]; arr[gt] = v;
        gt--;
      } else {
        i++;
      }
    }
    if (k < lt) right = lt - 1;
    else if (k > gt) left = gt + 1;
    else return;
  }
}

export function metrics({ y, w, h }) {
  let s = 0, s2 = 0, n = 0;
  const g = new Float32Array((w - 2) * (h - 2));
  for (let r = 1; r < h - 1; r++) {
    for (let c = 1; c < w - 1; c++) {
      const i = r * w + c;
      const lap = y[i - 1] + y[i + 1] + y[i - w] + y[i + w] - 4 * y[i];
      s += lap; s2 += lap * lap; n++;
      const gx = y[i - w + 1] + 2 * y[i + 1] + y[i + w + 1] - y[i - w - 1] - 2 * y[i - 1] - y[i + w - 1];
      const gy = y[i + w - 1] + 2 * y[i + w] + y[i + w + 1] - y[i - w - 1] - 2 * y[i - w] - y[i - w + 1];
      g[(r - 1) * (w - 2) + c - 1] = Math.sqrt(gx * gx + gy * gy) * 0.125; // Sobel / 8: px-to-px step in 0..255
    }
  }
  const lapVar = s2 / n - (s / n) ** 2;
  const k = Math.floor(g.length * 0.9);
  quickselect(g, k);
  let a = 0;
  for (let i = k; i < g.length; i++) a += g[i];
  return { lap: +((lapVar * 1000) / 255 ** 2).toFixed(2), acut: +(a / (g.length - k)).toFixed(2) };
}

const median = (xs) => { const s = [...xs].sort((a, b) => a - b); return s[Math.floor(s.length / 2)]; };

const browser = await pw.chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: (process.env.BENCH_ARGS || '--use-angle=metal --enable-gpu --ignore-gpu-blocklist').split(' ').filter(Boolean),
});
const results = [];
for (const [pname, profile] of Object.entries(PROFILES)) {
  if (only && only !== pname) continue;
  const context = await browser.newContext(profile);
  const page = await context.newPage();
  const problems = [];
  let tiles = 0, tileBytes = 0;
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') problems.push(`console.error: ${m.text()}`); });
  page.on('response', async (r) => {
    if (!/\.webp($|\?)/.test(r.url())) return;
    tiles++;
    tileBytes += Number(r.headers()['content-length'] ?? 0) || (await r.body().catch(() => Buffer.alloc(0))).length;
  });
  let booted = false;
  for (const v of VIEWS.filter((v) => !pick || pick.includes(v.key))) {
    const [vx, vy, vs] = v.view.split(',').map(Number);
    const per = [];
    let level = null;
    for (let k = 0; k < runs; k++) {
      tiles = 0; tileBytes = 0;
      if (!booted) {
        await page.goto(`http://127.0.0.1:${port}/?backend=webgl2&debug=1&lang=pt&view=${v.view}${extra}`);
        await page.addStyleTag({ content: '#hud, #bar, #result { display: none !important; }' });
        await page.waitForFunction(
          () => window.itaverso?.marks?.viewport_complete && document.documentElement.dataset.phase === 'map',
          null,
          { timeout: 90_000 },
        );
        await page.waitForTimeout(250);
        booted = true;
      } else {
        const prevSeq = await page.evaluate(() => window.itaverso.marks.view_complete_seq ?? 0);
        await page.evaluate(([x, y, s]) => window.itaverso.goTo(x, y, s, false), [vx, vy, vs]);
        await page.waitForFunction(
          (s) => (window.itaverso?.marks?.view_complete_seq ?? 0) > s,
          prevSeq,
          { timeout: 30_000 },
        );
        await page.waitForTimeout(250);
      }
      const png = await page.screenshot({ type: 'png' });
      // the level the wasm drew and whether every wanted tile was loaded (debug stats, 2 Hz)
      const st = await page.evaluate(() => new Promise((resolve) => {
        const orig = window.itaverso.stats;
        const t = setTimeout(() => resolve({}), 2000);
        window.itaverso.stats = (json) => { orig(json); clearTimeout(t); window.itaverso.stats = orig; resolve(JSON.parse(json)); };
      }));
      level = st.z ?? null;
      if (st.tiles && st.tiles.loaded < st.tiles.wanted) problems.push(`${v.key}: ${st.tiles.loaded}/${st.tiles.wanted} tiles loaded`);
      per.push({ ...metrics(await luma(png)), tiles, kb: Math.round(tileBytes / 1024), scale: st.scale });
      if (k === 0) {
        const meta = await sharp(png).metadata();
        const S = 360;
        await sharp(png).extract({ left: Math.round((meta.width - S) / 2), top: Math.round((meta.height - S) / 2), width: S, height: S })
          .png().toFile(join(outDir, `${label}-${pname}-${v.key}.png`));
      }
    }
    const r = {
      profile: pname, view: v.key, at: v.view, level,
      lap: median(per.map((p) => p.lap)), acut: median(per.map((p) => p.acut)),
      scale: per[0].scale, tiles: median(per.map((p) => p.tiles)), kb: median(per.map((p) => p.kb)), runs: per,
    };
    results.push(r);
    console.log(`${pname.padEnd(7)} ${v.key.padEnd(12)} z${r.level ?? '?'} s${r.scale}  lap ${String(r.lap).padStart(7)}  acut ${String(r.acut).padStart(6)}  tiles ${r.tiles}  ${r.kb} KiB`);
  }
  if (problems.length) console.error(pname, 'problems:', problems.slice(0, 5));
  await context.close();
}
await browser.close();
server.close();
await writeFile(join(outDir, `${label}.json`), JSON.stringify({ label, dist, tiles: tilesDir, query: extra, runs, results }, null, 1));
