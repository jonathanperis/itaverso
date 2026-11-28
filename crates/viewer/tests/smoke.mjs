// Headless smoke test: serves ./dist, opens the viewer, waits until the first
// tiles are on screen and the sprites have run for a few seconds, fails on any
// page error / console error, checks that the HUD shows only with ?debug=1, and
// saves a screenshot. It also checks the `?view=` URL state (#41): the formatting in
// `viewurl.js`, that a load with `?view=` keeps its URL exactly, and that a double click
// zooms in x2 and updates only `view` in the address bar, with replaceState.
//
//   node tests/smoke.mjs [dist] [query] [screenshot.png]
//
// Needs `playwright-core` (or `playwright`) resolvable and a Chromium; set
// CHROME_PATH to use a specific binary.
import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';

const pw = await import('playwright-core').catch(() => import('playwright'));
const [dist = 'dist', query = '?backend=webgl2', shot = 'smoke.png'] = process.argv.slice(2);

// ---- viewurl.js, no browser needed
const vu = await import(pathToFileURL(resolve(dist, 'viewurl.js')).href);
assert.equal(vu.formatView(57792, 15680, 2), '57792,15680,2');
assert.equal(vu.formatView(57792.4, -0.3, 1.23456), '57792,0,1.235');
assert.equal(vu.formatView(100.5, 200.49, 0.2), '101,200,0.2');
assert.deepEqual(vu.parseView('57792,15680,2'), [57792, 15680, 2]);
assert.deepEqual(vu.parseView(vu.formatView(...vu.parseView('1,2,0.5'))), [1, 2, 0.5]);
for (const bad of ['', '1,2', '1,2,0', '1,,2', 'a,b,c', '1,2,3,4']) assert.equal(vu.parseView(bad), null, bad);
assert.equal(vu.getParam('?lang=en&view=1,2,3', 'view'), '1,2,3');
assert.equal(vu.getParam('?lang=en', 'view'), null);
assert.equal(vu.withParam('?view=1,2,3&lang=en&debug=1', 'view', '4,5,6'), '?view=4,5,6&lang=en&debug=1');
assert.equal(vu.withParam('?lang=en', 'view', '4,5,6'), '?lang=en&view=4,5,6');
assert.equal(vu.withParam('', 'view', '4,5,6'), '?view=4,5,6');
assert.equal(vu.withParam('?view=1,2,3', 'view', null), '');
assert.equal(vu.withParam('?viewer=x&view=1,2,3', 'view', '7,8,9'), '?viewer=x&view=7,8,9');
console.log('viewurl.js OK');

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
if (!(await page.isVisible('#compass'))) problems.push('#compass not visible');
const compass = await page.getAttribute('#compass', 'aria-label');
if (!/39°/.test(compass ?? '')) problems.push(`compass label: ${compass}`);
// a plain load leaves the URL alone (no ?view= until the visitor moves the map)
if ((await page.evaluate(() => location.search)) !== query) problems.push(`URL changed on load: ${await page.evaluate(() => location.search)}`);
const hud = debug ? await page.textContent('#hud') : JSON.stringify(await page.evaluate(() => window.itaverso.marks));
await page.screenshot({ path: shot });
console.log(hud);

// ---- URL state (#41): a load with ?view= keeps it exactly; a double click zooms in x2 about
// the point and rewrites only `view`, without a history entry
if (!debug) {
  const start = `?view=57792,15680,2&lang=en&${query.replace(/^\?/, '')}`;
  await page.goto(`http://127.0.0.1:${port}/${start}`);
  try {
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForTimeout(1500);
    const s0 = await page.evaluate(() => location.search);
    if (s0 !== start) problems.push(`?view= load did not round-trip: ${s0}`);
    const h0 = await page.evaluate(() => history.length);
    // Frame-paced, not time-paced: on SwiftShader in CI the map runs at ~6 fps (~160 ms a
    // frame). The detector (camera.rs, Taps::up) accepts a press and its release in the same
    // frame, and needs the two clicks in different frames with the second release within 0.35 s
    // of the first. So: click, wait for exactly one rendered frame (rAF, then a task, so that
    // frame's update has run), click again. That's about one frame apart at any frame rate.
    const nextFrame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0))));
    await page.mouse.move(450, 350);
    await page.waitForTimeout(300);
    await nextFrame();
    await page.mouse.down();
    await page.mouse.up();
    await nextFrame();
    await page.mouse.down();
    await page.mouse.up();
    // the eased zoom plus the 400 ms URL debounce can take a few slow frames: poll for it
    await page
      .waitForFunction(() => /[?&]view=[^&]*,1(&|$)/.test(location.search), null, { timeout: 6000 })
      .catch(() => {});
    const s1 = await page.evaluate(() => location.search);
    const v = vu.parseView(vu.getParam(s1, 'view'));
    if (!v || Math.abs(v[2] - 1) > 0.01) problems.push(`double click: expected scale 1, URL ${s1}`);
    if (s1.includes('%2C')) problems.push(`commas encoded: ${s1}`);
    if (vu.withParam(s1, 'view', '57792,15680,2') !== start) problems.push(`other params changed: ${s1}`);
    if ((await page.evaluate(() => history.length)) !== h0) problems.push('URL update pushed a history entry');
    console.log('url state', s0, '->', s1);
  } catch (e) {
    problems.push(`url state: ${e.message}`);
  }
}
await browser.close();
server.close();

for (const n of notFound) problems.push(`http ${n}`);
if (problems.length) {
  console.error('FAILED:\n' + problems.join('\n'));
  process.exit(1);
}
console.log('OK');
