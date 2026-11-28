// Headless smoke test: serves ./dist, opens the viewer, waits until the first
// tiles are on screen and the sprites have run for a few seconds, fails on any
// page error / console error, checks that the HUD shows only with ?debug=1, and
// saves a screenshot.
//
//   node tests/smoke.mjs [dist] [query] [screenshot.png]
//
// Needs `playwright-core` (or `playwright`) resolvable and a Chromium; set
// CHROME_PATH to use a specific binary.
import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const pw = await import('playwright-core').catch(() => import('playwright'));
const [dist = 'dist', query = '?backend=webgl2', shot = 'smoke.png'] = process.argv.slice(2);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.wesl': 'text/plain', '.webp': 'image/webp', '.txt': 'text/plain' };

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  let file = join(dist, path);
  try {
    if ((await stat(file)).isDirectory()) file = join(file, 'index.html');
    const body = await readFile(file);
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' });
    res.end(body);
  } catch {
    res.writeHead(404);
    res.end('not found');
  }
}).listen(0);
const port = server.address().port;

const browser = await pw.chromium.launch({
  executablePath: process.env.CHROME_PATH || undefined,
  args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist', '--enable-unsafe-webgpu'],
});
const page = await browser.newPage({ viewport: { width: 900, height: 700 }, deviceScaleFactor: 1 });
const problems = [];
const notFound = [];
page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() === 'error') problems.push(`console.error: ${m.text()}`);
});
page.on('response', (r) => { if (r.status() >= 400) notFound.push(`${r.status()} ${r.url()}`); });

const url = `http://127.0.0.1:${port}/${query}`;
console.log('opening', url);
await page.goto(url);
try {
  // the splash has faded to the map: the first tiles are on screen
  await page.waitForFunction(() => window.itaverso?.marks?.first_tile && document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
  await page.waitForTimeout(5000);
} catch (e) {
  problems.push(`timeout waiting for first tile: ${e.message} (phase ${await page.evaluate(() => document.documentElement.dataset.phase)})`);
}
// map first (#129): the stats HUD and benchmark links only with ?debug=1
const debug = new URLSearchParams(query).get('debug') === '1';
if ((await page.isVisible('#hud')) !== debug) problems.push(`#hud visible should be ${debug}`);
for (const id of ['zoom-in', 'zoom-out', 'home', 'about-btn']) {
  if (!(await page.isVisible(`#${id}`))) problems.push(`#${id} not visible`);
}
const hud = debug ? await page.textContent('#hud') : JSON.stringify(await page.evaluate(() => window.itaverso.marks));
await page.screenshot({ path: shot });
console.log(hud);
await browser.close();
server.close();

for (const n of notFound) problems.push(`http ${n}`);
if (problems.length) {
  console.error('FAILED:\n' + problems.join('\n'));
  process.exit(1);
}
console.log('OK');
