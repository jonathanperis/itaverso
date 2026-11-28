// Headless smoke test: serves ./dist, opens the viewer, waits until the first
// tiles are on screen and the sprites have run for a few seconds, fails on any
// page error / console error, checks that the HUD shows only with ?debug=1, and
// saves a screenshot. It also checks the `?view=` URL state (#41): the formatting in
// `viewurl.js`, that a load with `?view=` keeps its URL exactly, and that a double click
// zooms in x2 and updates only `view` in the address bar, with replaceState. And the place panel
// (#42): the hit test in `places.js`, a single click on the Igreja Matriz opens the panel with its
// name and `?b=` (a double click does not), Esc closes it, and a `?b=` link opens it on load.
// The About sheet's support section (#72): the Buy Me a Coffee link and the Pix key, whose copy
// button fills the clipboard and shows the toast over the open sheet.
// Wikimedia photos are answered locally, so the test needs no network.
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

// ---- places.js hit test, no browser needed
const pl = await import(pathToFileURL(resolve(dist, 'places.js')).href);
{
  const sq = [[[0, 0], [10, 0], [10, 10], [0, 10]]];
  assert.ok(pl.inRings(5, 5, sq));
  assert.ok(!pl.inRings(15, 5, sq));
  // a courtyard (hole) is not the building
  assert.ok(!pl.inRings(5, 5, [[[0, 0], [10, 0], [10, 10], [0, 10]], [[4, 4], [6, 4], [6, 6], [4, 6]]]));
  // the roof sits h px up the screen: a point above the footprint hits, below it does not
  assert.ok(pl.inSwept(5, -6, sq, 8));
  assert.ok(!pl.inSwept(5, -9, sq, 8));
  assert.ok(!pl.inSwept(5, 11, sq, 8));
  const house = { id: 'w1', b: 'house', g: sq, h: 8 };
  const front = { id: 'w2', b: 'yes', g: [[[0, 12], [10, 12], [10, 20], [0, 20]]], h: 4 };
  const park = { id: 'w3', t: 'leisure=park', g: [[[-50, -50], [60, -50], [60, 60], [-50, 60]]] };
  const shop = { id: 'n4', t: 'shop=bakery', n: 'Padaria', p: [30, 30] };
  const fs = [park, house, front, shop];
  assert.equal(pl.hitTest(fs, 5, 5, 1)?.id, 'w1');
  // where the front building's roof covers the house behind it, the front one wins
  assert.equal(pl.hitTest(fs, 5, 9, 1)?.id, 'w2');
  assert.equal(pl.hitTest(fs, 40, 40, 1)?.id, 'w3');
  assert.equal(pl.hitTest(fs, 36, 30, 1)?.id, 'n4'); // within 14 CSS px of the point
  assert.equal(pl.hitTest(fs, 36, 30, 0.2)?.id, 'w3'); // zoomed in, 6 px is too far
  assert.equal(pl.hitTest(fs, 500, 500, 1), null);
  assert.deepEqual(pl.regionKeys(2047, 10, 2049, 10, 2048), ['0_0', '1_0']);
  assert.equal(pl.typeLabel(house, false), 'Casa');
  assert.equal(pl.typeLabel({ b: 'church', t: 'amenity=place_of_worship' }, true), 'Church');
  assert.equal(pl.typeLabel({ b: 'yes', t: 'shop=something_new' }, false), 'Comércio');
  assert.equal(pl.placeName(shop, false), 'Padaria');
  assert.equal(pl.placeName({ n: 'X', lm: { n: { pt: 'Igreja', en: 'Church' } } }, true), 'Church');
  assert.equal(pl.placeName(house, true), 'House');
  assert.equal(pl.osmUrl('w444654386'), 'https://www.openstreetmap.org/way/444654386');
  assert.ok(pl.validId('n1') && !pl.validId('x1') && !pl.validId('w1<'));
}
console.log('places.js OK');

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
// landmark photos are hotlinked from Wikimedia Commons: answer them here (a 1 x 1 PNG)
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=', 'base64');
await page.route(/^https:\/\/[a-z.]*wikimedia\.org\//, (r) => r.fulfill({ contentType: 'image/png', body: PNG }));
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

// ---- support (#72): in the About sheet only, never on the map
const PIX = '19362f78-50ac-49fc-ad02-a67527d15e5a';
try {
  if (await page.isVisible('#support-bmc')) problems.push('support link visible on the map');
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: `http://127.0.0.1:${port}` });
  await page.click('#about-btn');
  await page.waitForSelector('#about[open] #support-bmc', { state: 'visible', timeout: 5000 });
  const bmc = await page.$eval('#support-bmc', (a) => ({ href: a.getAttribute('href'), target: a.target, rel: a.rel }));
  if (bmc.href !== 'https://buymeacoffee.com/jonathanperis' || bmc.target !== '_blank' || !/\bnoopener\b/.test(bmc.rel)) problems.push(`Buy Me a Coffee link: ${JSON.stringify(bmc)}`);
  const key = (await page.textContent('#pix-key'))?.trim();
  if (key !== PIX) problems.push(`Pix key: ${key}`);
  await page.click('#pix-copy');
  await page.waitForFunction(() => document.querySelector('#about #toast.on')?.textContent === 'Chave Pix copiada', null, { timeout: 3000 })
    .catch(async () => problems.push(`Pix toast: ${await page.evaluate(() => `${document.getElementById('toast').parentNode.id || 'body'}: ${document.getElementById('toast').textContent}`)}`));
  const clip = await page.evaluate(() => navigator.clipboard.readText()).catch((e) => `error ${e.message}`);
  if (clip !== PIX) problems.push(`Pix clipboard: ${clip}`);
  if (!(await page.evaluate(() => document.getElementById('about').open))) problems.push('Pix copy closed the About sheet');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  if (await page.evaluate(() => document.getElementById('toast').parentNode !== document.body)) problems.push('toast not back in the body after closing the sheet');
  console.log('support', bmc.href, key);
} catch (e) {
  problems.push(`support: ${e.message}`);
}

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
    // the double click must not have opened the place panel (#42)
    if (await page.evaluate(() => document.getElementById('place').open)) problems.push('double click opened the place panel');
    console.log('url state', s0, '->', s1);
  } catch (e) {
    problems.push(`url state: ${e.message}`);
  }
}
// ---- place panel (#42): one click on the Matriz (the centre of ?view=57792,15680,2), in PT
// (the URL-state test above saved EN as the visitor's choice)
if (!debug) {
  const start = `?view=57792,15680,2&lang=pt&${query.replace(/^\?/, '')}`;
  await page.goto(`http://127.0.0.1:${port}/${start}`);
  try {
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForTimeout(1500);
    if (await page.evaluate(() => document.getElementById('place').open)) problems.push('place panel open before any tap');
    await page.mouse.move(450, 350);
    await page.waitForTimeout(100);
    await page.mouse.down();
    await page.waitForTimeout(60);
    await page.mouse.up();
    await page.waitForSelector('#place[open]', { timeout: 5000 });
    const name = await page.textContent('#place-title');
    if (name !== 'Igreja Matriz de Santana') problems.push(`place panel name: ${name}`);
    const badges = await page.textContent('#place-badges');
    if (!/IPHAN/.test(badges) || !/CONDEPHAAT/.test(badges)) problems.push(`heritage badges: ${badges}`);
    if (!/OpenStreetMap/.test(await page.textContent('#place-src'))) problems.push('place panel: no OSM credit');
    if (!(await page.isVisible('#place-photo'))) problems.push('place panel: no photo');
    if (!(await page.evaluate(() => document.querySelector('.hl')?.classList.contains('on')))) problems.push('no highlight');
    const s1 = await page.evaluate(() => location.search);
    if (vu.getParam(s1, 'b') !== 'w444654386') problems.push(`place URL: ${s1}`);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(400);
    if (await page.evaluate(() => document.getElementById('place').open)) problems.push('Esc did not close the place panel');
    if (vu.getParam(await page.evaluate(() => location.search), 'b') != null) problems.push('?b= left after closing');
    console.log('place panel', name, s1);

    // a ?b= link (no ?view=) opens the panel on load, in English with ?lang=en
    await page.goto(`http://127.0.0.1:${port}/?b=w444654386&lang=en&${query.replace(/^\?/, '')}`);
    await page.waitForSelector('#place[open]', { timeout: 90_000 });
    const en = await page.textContent('#place-title');
    if (en !== 'Parish Church of Santana') problems.push(`?b= place panel name: ${en}`);
    console.log('?b= link', en);
  } catch (e) {
    problems.push(`place panel: ${e.message}`);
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
