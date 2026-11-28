// Tile-streaming benchmark (#135): serves ./dist over a throttled local server, opens the
// map in headless Chromium at a phone and a desktop size, and runs the same scripted pans,
// flings and zooms (real touch / mouse / wheel input, not the camera hooks). Reports:
//
// * blank-tile frames: frames where an on-screen drawn tile has neither its own texture, a
//   loaded ancestor, nor all its children (counted by the wasm, `stats.blank`), after the
//   first full view;
// * frame time p50 / p95 during motion (requestAnimationFrame intervals), and fps p50 / p5;
// * time to the first full view (`viewport_complete`, from navigation start);
// * tile requests and bytes served, and requests cancelled before they finished.
//
//   node tests/stream-bench.mjs <dist> <out-dir> [label] [--video] [--only=phone|desktop]
//
// Writes <out-dir>/<label>-<profile>.json, <label>-<profile>-zoomed-out.png (the most
// zoomed-out view the script reaches) and, with --video, a .webm of the run. The network is
// throttled in the server (latency + one shared bandwidth budget), the same for every run.
// Needs `playwright-core` (or `playwright`) and a Chromium; CHROME_PATH picks a binary.
import { createServer } from 'node:http';
import { readFile, stat, mkdir, rename, writeFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const pw = await import('playwright-core').catch(() => import('playwright'));
const args = process.argv.slice(2);
const flags = new Set(args.filter((a) => a.startsWith('--')));
const [dist = 'dist', outDir = 'bench-out', label = 'run'] = args.filter((a) => !a.startsWith('--'));
const only = [...flags].find((f) => f.startsWith('--only='))?.slice(7);
const video = flags.has('--video');
const query = process.env.BENCH_QUERY || '?backend=webgl2&debug=1';
await mkdir(outDir, { recursive: true });

const PROFILES = {
  // a mid-range phone on 4G: 390 x 844 CSS px at 3x, 150 ms latency, 12 Mbit/s, CPU slowed 4x
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true, latency: 150, bps: 1.5e6, cpu: 4 },
  // a laptop on home broadband: 1440 x 900 at 2x, 40 ms, 40 Mbit/s
  desktop: { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, isMobile: false, hasTouch: false, latency: 40, bps: 5e6, cpu: 1 },
};

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.wesl': 'text/plain', '.webp': 'image/webp', '.txt': 'text/plain', '.svg': 'image/svg+xml', '.webmanifest': 'application/manifest+json', '.ico': 'image/x-icon' };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// One shared link: each response waits `latency`, then streams in 16 KiB chunks paced by a
// single bandwidth budget, so parallel requests share it like a real connection.
function serve(profile, net) {
  let linkFree = 0;
  return createServer(async (req, res) => {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
    let file = join(dist, path);
    let body;
    try {
      if ((await stat(file)).isDirectory()) file = join(file, 'index.html');
      body = await readFile(file);
    } catch {
      res.writeHead(404);
      res.end('not found');
      return;
    }
    const tile = path.includes('/assets/tiles/') && path.endsWith('.webp');
    const throttled = tile || net.throttleAll;
    if (tile) net.requests++;
    let sent = 0;
    let closed = false;
    res.on('close', () => {
      closed = true;
      if (tile && sent < body.length) net.cancelled++;
    });
    if (throttled) await sleep(profile.latency);
    if (closed) return;
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'content-length': body.length, 'cache-control': 'no-cache' });
    if (!throttled) { res.end(body); return; }
    const CH = 16384;
    while (sent < body.length && !closed) {
      const n = Math.min(CH, body.length - sent);
      const now = Date.now();
      const start = Math.max(now, linkFree);
      linkFree = start + (n / profile.bps) * 1000;
      if (linkFree - now > 1) await sleep(linkFree - now);
      if (closed) break;
      res.write(body.subarray(sent, sent + n));
      sent += n;
      if (tile) net.bytes += n;
    }
    if (!closed) res.end();
  }).listen(0);
}

function pct(sorted, q) {
  return sorted.length ? sorted[Math.min(sorted.length - 1, Math.round((sorted.length - 1) * q))] : null;
}

async function run(name) {
  const profile = PROFILES[name];
  const net = { requests: 0, bytes: 0, cancelled: 0, throttleAll: false };
  const server = serve(profile, net);
  const port = server.address().port;
  const browser = await pw.chromium.launch({
    executablePath: process.env.CHROME_PATH || undefined,
    args: (process.env.BENCH_ARGS || '--ignore-gpu-blocklist --enable-gpu-rasterization').split(' ').filter(Boolean),
  });
  const { latency, bps, cpu, ...ctxOpts } = profile;
  const context = await browser.newContext({
    ...ctxOpts,
    ...(video ? { recordVideo: { dir: outDir, size: profile.viewport } } : {}),
  });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  if (cpu > 1) await cdp.send('Emulation.setCPUThrottlingRate', { rate: cpu });
  const problems = [];
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') problems.push(`console.error: ${m.text()}`); });
  // frame intervals from requestAnimationFrame, and the motion windows the script marks
  await page.addInitScript(() => {
    window.__frames = [];
    window.__motion = [];
    const tick = (t) => { window.__frames.push(t); requestAnimationFrame(tick); };
    requestAnimationFrame(tick);
  });
  await page.goto(`http://127.0.0.1:${port}/${query}`);
  await page.addStyleTag({ content: '#hud, #bar, #result { display: none !important; }' });
  await page.waitForFunction(() => window.itaverso?.marks?.viewport_complete && document.documentElement.dataset.phase === 'map', null, { timeout: 120_000 });
  const firstFull = await page.evaluate(() => window.itaverso.marks.viewport_complete);
  await sleep(1500);

  const W = profile.viewport.width;
  const H = profile.viewport.height;
  const touch = profile.hasTouch;
  const mark = (on) => page.evaluate((on) => window.__motion.push([on, performance.now()]), on);

  // a drag from (x0, y0) by (dx, dy) over `ms`, then release (a short one is a fling)
  async function drag(x0, y0, dx, dy, ms) {
    const steps = Math.max(2, Math.round(ms / 16));
    if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x0, y: y0, id: 1 }] });
    else { await page.mouse.move(x0, y0); await page.mouse.down(); }
    const t0 = Date.now();
    for (let i = 1; i <= steps; i++) {
      const k = i / steps;
      const x = x0 + dx * k;
      const y = y0 + dy * k;
      if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y, id: 1 }] });
      else await page.mouse.move(x, y);
      const due = t0 + k * ms;
      if (due > Date.now()) await sleep(due - Date.now());
    }
    if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    else await page.mouse.up();
  }
  // zoom by `factor` (> 1 zooms out) over `ms`: wheel on desktop, pinch on the phone
  async function zoom(factor, ms) {
    const steps = Math.max(2, Math.round(ms / 33));
    if (touch) {
      const c = { x: W / 2, y: H / 2 };
      const d0 = 140;
      const d1 = d0 / factor;
      const pts = (d) => [{ x: c.x - d / 2, y: c.y, id: 1 }, { x: c.x + d / 2, y: c.y, id: 2 }];
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: pts(d0) });
      for (let i = 1; i <= steps; i++) {
        await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: pts(d0 * Math.pow(d1 / d0, i / steps)) });
        await sleep(ms / steps);
      }
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    } else {
      await page.mouse.move(W / 2, H / 2);
      // the viewer zooms by exp(dy * 0.002) per pixel of wheel delta
      const per = Math.log(factor) / 0.002 / steps;
      for (let i = 0; i < steps; i++) { await page.mouse.wheel(0, per); await sleep(ms / steps); }
    }
  }

  // The drawn map is a strip along the coast (east-west), so the pans and flings run mostly
  // along it: what shows on screen should be drawing, not undrawn paper.
  const script = [
    ['slow pan east', () => drag(W * 0.8, H * 0.5, -W * 0.6, H * 0.03, 1200)],
    ['slow pan west', () => drag(W * 0.2, H * 0.5, W * 0.6, -H * 0.03, 1200)],
    ['fling east', () => drag(W * 0.7, H * 0.5, -W * 0.35, 0, 110), 1600],
    ['fling west', () => drag(W * 0.3, H * 0.5, W * 0.35, H * 0.02, 110), 1600],
    ['zoom out x2.5', () => zoom(2.5, 1000), 600],
    ['pan zoomed out', () => drag(W * 0.8, H * 0.5, -W * 0.6, H * 0.05, 1200)],
    ['fling zoomed out', () => drag(W * 0.7, H * 0.5, -W * 0.4, 0, 110), 1600],
    ['zoom in x6', () => zoom(1 / 6, 1400), 600],
    ['pan zoomed in', () => drag(W * 0.2, H * 0.5, W * 0.6, -H * 0.05, 1200)],
    ['fling zoomed in', () => drag(W * 0.3, H * 0.5, W * 0.4, 0, 110), 1600],
    ['zoom out to the limit', () => zoom(40, 1600), 1500],
  ];
  const segments = [];
  let zoomedOut = null;
  for (const [what, act, settle = 300] of script) {
    await mark(true);
    await act();
    await sleep(settle);
    await mark(false);
    segments.push(what);
    if (what.startsWith('zoom out to the limit')) {
      zoomedOut = join(outDir, `${label}-${name}-zoomed-out.png`);
      await page.screenshot({ path: zoomedOut });
    }
  }
  await sleep(800); // let the 2 Hz stats catch up

  const res = await page.evaluate(() => {
    const f = window.__frames;
    const m = window.__motion;
    const dts = [];
    for (let i = 0; i + 1 < m.length; i += 2) {
      const [a, b] = [m[i][1], m[i + 1][1]];
      for (let j = 1; j < f.length; j++) if (f[j - 1] >= a && f[j] <= b) dts.push(f[j] - f[j - 1]);
    }
    return { dts, marks: m.map(([on, t]) => Math.round(t)) };
  });
  // the wasm's own counters come through the debug stats (`?debug=1`)
  const stats = await page.evaluate(() => new Promise((resolve) => {
    const orig = window.itaverso.stats;
    window.itaverso.stats = (json) => { orig(json); resolve(JSON.parse(json)); };
  }));
  const dts = res.dts.sort((a, b) => a - b);
  const p50 = pct(dts, 0.5);
  const p95 = pct(dts, 0.95);
  const out = {
    label, profile: name, viewport: profile.viewport, dpr: profile.deviceScaleFactor,
    network: { latency_ms: profile.latency, mbit_s: (profile.bps * 8) / 1e6 }, cpu_slowdown: cpu,
    backend: stats.backend, adapter: stats.adapter,
    time_to_first_full_view_ms: firstFull,
    motion_frames: dts.length,
    frame_ms: { p50: +p50?.toFixed(2), p95: +p95?.toFixed(2), p99: +pct(dts, 0.99)?.toFixed(2), max: +dts.at(-1)?.toFixed(1) },
    fps: { p50: +(1000 / p50).toFixed(1), p5: +(1000 / p95).toFixed(1) },
    frames_over_50ms: dts.filter((d) => d > 50).length,
    blank_tile_frames_after_first_full: stats.blank?.frames ?? null,
    frames_after_first_full: stats.blank?.after_full ?? null,
    blank_tile_frames_total: stats.blank?.total ?? null,
    tile_requests: net.requests,
    tile_requests_cancelled: net.cancelled,
    tile_mb: +(net.bytes / 1048576).toFixed(2),
    tiles: stats.tiles,
    // [start, end] of each segment, ms from navigation start (about the start of a --video)
    segments: segments.map((what, i) => [what, res.marks[2 * i], res.marks[2 * i + 1]]),
    problems,
  };
  const pageVideo = page.video();
  await context.close();
  if (pageVideo) await rename(await pageVideo.path(), join(outDir, `${label}-${name}.webm`));
  await browser.close();
  server.close();
  console.log(JSON.stringify(out));
  return out;
}

const results = [];
for (const name of Object.keys(PROFILES)) {
  if (only && only !== name) continue;
  const r = await run(name);
  results.push(r);
  await writeFile(join(outDir, `${label}-${name}${video ? '-video' : ''}.json`), JSON.stringify(r, null, 1));
}
if (results.some((r) => r.problems.length)) {
  console.error('problems:', results.flatMap((r) => r.problems));
}
