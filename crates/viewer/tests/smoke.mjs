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
// Search (#43): the matching in `search.js` (also on the real index when the dist has one), `/`
// opens the sheet, typing "matriz" lists the Igreja Matriz, choosing it with the keyboard opens
// the place panel and sets `?b=`, Esc closes the sheet, and a `?list=` link opens the shared list.
// Wikimedia photos are answered locally, so the test needs no network.
// Live layers (#155): `live.js`'s URL and backoff rules; a load without `?live=` opens no
// WebSocket and does not even fetch live.js; and, on a `?debug=1` run, it builds and starts
// `itaverso-server --demo` on a free port, then checks that demo entities arrive within 2 s of
// the first frame, that a marker moves between server reports (interpolated, not stepping),
// that a dropped Delta (a `seq` gap) brings a fresh Snapshot, and that killing and restarting
// the server reconnects without a reload.
// Analytics & error reporting (#73): `report.js` strips URLs/query strings, no analytics script
// or `/report` call fires on local builds without a live server, zero cookies / non-lang
// localStorage keys exist, the About sheet discloses `"Estatísticas anônimas, sem cookies"`,
// and on a `?debug=1` live run `first_tile`, `viewport_complete`, and a forced backend failure
// show up in `/metrics` with no `?view=` / `?b=` leakage.
// It saves a second screenshot with the markers
// (`<screenshot>-live.png`). Then the plane sprites (#58): each drawn plane's group matches its
// type designator, plane and shadow are both on screen with the plane above, a click on a plane
// opens the panel with its callsign, type and altitude, and day / night screenshots
// (`<screenshot>-planes-day.png`, `-planes-night.png`). SMOKE_LIVE=0 skips that part;
// Weather (#60): no sky layers without weather, `?weather=` and reduced motion turn them on and
// off, and with the demo server the cloud mask is drawn and the About sheet shows "Imagem de
// satélite das HH:MM". Tide (#61): no tide layer without a sea level, `?tide=` turns it on (low and
// high tide look different on the beach), a bad value is ignored, reduced motion stops the foam, and
// with the demo server the live sea level is drawn and its level shown in the About sheet. LIVE_SERVER_BIN uses a prebuilt server binary instead of `cargo build -p itaverso-server`.
//
//   node tests/smoke.mjs [dist] [query] [screenshot.png]
//
// Needs `playwright-core` (or `playwright`) resolvable and a Chromium; set
// CHROME_PATH to use a specific binary.
import { createServer, get as httpGet } from 'node:http';
import { spawn, spawnSync } from 'node:child_process';
import { readFile, stat } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { extname, join, normalize, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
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

// ---- search.js matching, no browser needed
const se = await import(pathToFileURL(resolve(dist, 'search.js')).href);
{
  assert.equal(se.fold('Itanhaém'), 'itanhaem');
  assert.equal(se.fold("  Sant’Anna, Praça D'água "), 'santanna praca dagua');
  const E = () => [
    { i: 'w1', n: 'Igreja Matriz de Santana', e: 'Parish Church of Santana', t: 'amenity=place_of_worship', b: 'church', a: 'Praça Narciso de Andrade', s: 'Centro', r: '28_7', l: 1 },
    { i: 'w2', n: 'Rua da Matriz', p: [1, 2], k: 'highway' },
    { i: 'n3', t: 'amenity=pharmacy', a: 'Rua João Mariano, 12', r: '0_0' },
    { i: 'n4', n: 'Itanhaém', p: [3, 4], k: 'place=locality' },
    { i: 'w5', n: 'Praia do Sonho', o: ['Praia dos Sonhos'], p: [5, 6], k: 'natural=beach' },
  ];
  const ids = (q) => se.search(E(), q).map((e) => e.i);
  assert.deepEqual(ids('matriz'), ['w1', 'w2']); // the landmark first
  assert.deepEqual(ids('MATRIZ'), ['w1', 'w2']);
  assert.deepEqual(ids('itanhaem'), ['n4']);
  assert.deepEqual(ids('igreja santana'), ['w1']);
  assert.deepEqual(ids('farmacia'), ['n3']); // by its type, unnamed
  assert.deepEqual(ids('joao mariano'), ['n3']); // by its address
  assert.deepEqual(ids('church'), ['w1']); // the English name
  assert.deepEqual(ids('sonhos'), ['w5']); // an alias
  assert.deepEqual(ids('atriz'), []); // words match from their start
  assert.deepEqual(ids('  '), []);
  assert.equal(se.kindLabel({ k: 'natural=beach' }, false), 'Praia');
  assert.equal(se.kindLabel({ k: 'highway' }, true), 'Street');
  assert.equal(se.entryName({ t: 'amenity=pharmacy' }, false), 'Farmácia');
  assert.equal(se.entryName({ n: 'Igreja', e: 'Church' }, true), 'Church');
  assert.deepEqual(se.parseList('w1,n2,x3,w1,r4%2Cw5'), ['w1', 'n2', 'r4', 'w5']);
  assert.deepEqual(se.parseList('%E0'), []);
  assert.equal(se.parseList(Array.from({ length: 50 }, (_, i) => `n${i + 1}`).join(',')).length, se.MAX_LIST);
  // the real index, when this dist was built with places data
  const idx = resolve(dist, 'assets/places/search.json');
  if (existsSync(idx)) {
    const j = JSON.parse(await readFile(idx, 'utf8'));
    if (j.f?.length) {
      assert.equal(se.search(j.f, 'matriz')[0]?.i, 'w444654386');
      assert.ok(se.search(j.f, 'itanhaem').length > 0);
      assert.ok(j.list.includes('w444654386'));
      console.log(`search index: ${j.f.length} entries`);
    }
  }
}
console.log('search.js OK');

// ---- live.js URL and backoff rules (#155), no browser needed
const lj = await import(pathToFileURL(resolve(dist, 'live.js')).href);
{
  assert.equal(lj.liveUrl('', undefined), null);
  assert.equal(lj.liveUrl('', ''), null);
  assert.equal(lj.liveUrl('?live=ws://127.0.0.1:8080/ws', undefined), 'ws://127.0.0.1:8080/ws');
  assert.equal(lj.liveUrl('', 'wss://live.example/ws'), 'wss://live.example/ws');
  assert.equal(lj.liveUrl('?live=ws://127.0.0.1:9/ws', 'wss://live.example/ws'), 'ws://127.0.0.1:9/ws'); // ?live= wins
  assert.equal(lj.liveUrl('?live=off', 'wss://live.example/ws'), null);
  assert.equal(lj.liveUrl('?live=https://x/ws', undefined), null);
  assert.equal(lj.liveUrl('?live=javascript:alert(1)', undefined), null);
  assert.deepEqual([0, 1, 2, 5, 6, 7, 20].map(lj.backoffMs), [1000, 2000, 4000, 32000, 60000, 60000, 60000]);
}
console.log('live.js OK');

// ---- report.js privacy & payload rules (#73), no browser needed
const rj = await import(pathToFileURL(resolve(dist, 'report.js')).href);
{
  assert.equal(rj.reportUrl('', undefined), null);
  assert.equal(rj.reportUrl('', ''), null);
  assert.equal(rj.reportUrl('?live=off', 'wss://live.example/ws'), null);
  assert.equal(rj.reportUrl('?view=57792,15680,2&b=w444654386', 'wss://live.jonathanperis.dev/ws'), 'https://live.jonathanperis.dev/report');
  assert.equal(rj.reportUrl('?live=ws://127.0.0.1:8080/ws&view=1,2,3', 'wss://live.example/ws'), 'http://127.0.0.1:8080/report');
  assert.equal(rj.coarseBrowser('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/130.0.0.0 Safari/537.36'), 'chrome');
  assert.equal(rj.coarseBrowser('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 HeadlessChrome/133.0.0.0 Safari/537.36'), 'chrome');
  assert.equal(rj.coarseBrowser('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/130.0.0.0 Safari/537.36 Edg/130.0.0.0'), 'edge');
  assert.equal(rj.coarseBrowser('Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:132.0) Gecko/20100101 Firefox/132.0'), 'firefox');
  assert.equal(rj.coarseBrowser('Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15'), 'safari');
  assert.equal(rj.coarseBrowser('curl/8.7.1'), 'other');
  assert.deepEqual(
    rj.buildReportPayload({ kind: 'backend_init_failure', browser: 'chrome', backend: 'webgpu' }),
    { kind: 'backend_init_failure', browser: 'chrome', backend: 'webgpu', version: rj.APP_VERSION },
  );
  assert.deepEqual(
    rj.buildReportPayload({ kind: 'first_tile', browser: 'firefox', backend: 'webgl2', ms: 412.6 }),
    { kind: 'first_tile', browser: 'firefox', backend: 'webgl2', version: rj.APP_VERSION, ms: 413 },
  );
  assert.equal(rj.buildReportPayload({ kind: 'first_tile', browser: 'chrome', backend: 'webgpu' }), null);
  assert.equal(rj.buildReportPayload({ kind: 'unknown', browser: 'chrome', backend: 'webgpu' }), null);
  const sent = [];
  const rep = rj.createReporter({ url: 'https://live.example/report', browser: 'chrome', send: (u, p) => sent.push([u, p]) });
  assert.equal(rep.error('backend_init_failure', 'webgpu'), true);
  assert.equal(rep.error('backend_init_failure', 'webgpu'), false);
  assert.equal(rep.timing('first_tile', 'webgpu', 500), true);
  assert.equal(rep.timing('first_tile', 'webgpu', 600), false);
  assert.equal(sent.length, 2);
}
console.log('report.js OK');

// ---- tier.js low-end mobile tier detection (#70), no browser needed
const tj = await import(pathToFileURL(resolve(dist, 'tier.js')).href);
{
  assert.equal(tj.detectDeviceTier({ coarse: true, viewportMin: 390, deviceMemory: 4, hardwareConcurrency: 8 }), 'low');
  assert.equal(tj.detectDeviceTier({ coarse: true, viewportMin: 390, deviceMemory: 8, hardwareConcurrency: 4 }), 'low');
  assert.equal(tj.detectDeviceTier({ coarse: false, viewportMin: 360, deviceMemory: 8, hardwareConcurrency: 8, renderer: 'ANGLE (ARM, Mali-G57 MC2, OpenGL ES)' }), 'low');
  assert.equal(tj.detectDeviceTier({ coarse: false, viewportMin: 360, renderer: 'PowerVR Rogue GE8320' }), 'low');
  assert.equal(tj.detectDeviceTier({ coarse: false, viewportMin: 900, deviceMemory: 4, hardwareConcurrency: 4, renderer: 'Mali-G57' }), 'standard');
  assert.equal(tj.detectDeviceTier({ coarse: true, viewportMin: 390, deviceMemory: 8, hardwareConcurrency: 8, renderer: 'Apple GPU' }), 'standard');
  assert.equal(tj.detectDeviceTier({ search: '?tier=low', coarse: false, viewportMin: 1440 }), 'low');
  assert.equal(tj.detectDeviceTier({ search: '?tier=standard', coarse: true, viewportMin: 360, deviceMemory: 2 }), 'standard');
}
console.log('tier.js OK');

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json', '.wesl': 'text/plain', '.webp': 'image/webp', '.txt': 'text/plain' };

// the production live server tag must be in the built page (#30)
const LIVE_META = /<meta name="itaverso-live" content="wss:\/\/live\.jonathanperis\.dev\/ws">\n?/;
if (!LIVE_META.test(await readFile(join(dist, 'index.html'), 'utf8'))) {
  console.error('FAILED: dist/index.html has no <meta name="itaverso-live" content="wss://live.jonathanperis.dev/ws">');
  process.exit(1);
}
for (const htmlFile of [join(dist, 'index.html'), join(dist, 'progress', 'index.html')]) {
  if (!existsSync(htmlFile)) continue;
  const html = await readFile(htmlFile, 'utf8');
  if (/cloudflareinsights\.com|googletagmanager\.com|gtag\/js/.test(html)) {
    console.error(`FAILED: analytics beacon injected into non-deploy build ${htmlFile}`);
    process.exit(1);
  }
}
console.log('live meta tag OK');

const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  let file = join(dist, path);
  try {
    if ((await stat(file)).isDirectory()) file = join(file, 'index.html');
    let body = await readFile(file);
    // the deployed page points at the production live server (#30); the smoke test stays
    // hermetic, so its copy of index.html has no live tag (a ?live= run uses the local server)
    if (extname(file) === '.html') body = Buffer.from(body.toString('utf8').replace(LIVE_META, ''));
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
const waitFrame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0))));
const tapAt = async (x, y) => {
  await page.mouse.move(x, y);
  await waitFrame();
  await page.mouse.down();
  await page.mouse.up();
};
// landmark photos are hotlinked from Wikimedia Commons: answer them here (a 1 x 1 PNG)
const PNG = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=', 'base64');
await page.route(/^https:\/\/[a-z.]*wikimedia\.org\//, (r) => r.fulfill({ contentType: 'image/png', body: PNG }));
const problems = [];
const notFound = [];
page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  // Bevy logs a shader that fails to compile through console.log, and the layer is just not drawn
  if (/failed to process shader/.test(m.text())) problems.push(`shader: ${m.text().slice(0, 300)}`);
  // while the live test has the server down on purpose, the browser logs each refused retry
  if (m.type() === 'error' && !(liveRestarting && /WebSocket|ERR_CONNECTION_REFUSED/.test(m.text()))) problems.push(`console.error: ${m.text()}`);
});
page.on('response', (r) => { if (r.status() >= 400) notFound.push(`${r.status()} ${r.url()}`); });
// live layers (#155): without ?live= (and no meta tag) no socket opens and live.js is not loaded
let liveExpected = false;
let liveRestarting = false;
const reportRequests = [];
const depthRequests = [];
page.on('websocket', (ws) => { if (!liveExpected) problems.push(`WebSocket opened without a live server: ${ws.url()}`); });
page.on('request', (r) => {
  if (/\/assets\/tiles\/depth\//.test(r.url())) depthRequests.push(r.url());
  if (/cloudflareinsights\.com|googletagmanager\.com/.test(r.url())) {
    problems.push(`analytics script requested in smoke test: ${r.url()}`);
  }
  if (r.method() === 'POST' && /\/report(\?|$)/.test(r.url())) {
    if (!liveExpected) problems.push(`report sent without a live server: ${r.url()}`);
    else reportRequests.push({ url: r.url(), body: r.postData() ?? '' });
  }
  if (!liveExpected && /\/live\.js(\?|$)/.test(r.url())) problems.push('live.js loaded without a live server');
});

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
  const aboutText = await page.textContent('#about');
  if (!/aisstream\.io/.test(aboutText ?? '')) problems.push('About sheet missing aisstream.io credit');
  if (!/ARTESP \(CC BY\)/.test(aboutText ?? '')) problems.push('About sheet missing ARTESP (CC BY) credit');
  if (!/Prefeitura de Itanhaém/.test(aboutText ?? '')) problems.push('About sheet missing Prefeitura de Itanhaém credit');
  if (!/Carros simulados/.test(aboutText ?? '')) problems.push('About sheet missing Carros simulados credit');
  const priv = (await page.textContent('#privacy-note'))?.trim();
  if (priv !== 'Estatísticas anônimas, sem cookies') problems.push(`privacy note: ${priv}`);
  await page.click('#pix-copy');
  await page.waitForFunction(() => document.querySelector('#about #toast.on')?.textContent === 'Chave Pix copiada', null, { timeout: 3000 })
    .catch(async () => problems.push(`Pix toast: ${await page.evaluate(() => `${document.getElementById('toast').parentNode.id || 'body'}: ${document.getElementById('toast').textContent}`)}`));
  const clip = await page.evaluate(() => navigator.clipboard.readText()).catch((e) => `error ${e.message}`);
  if (clip !== PIX) problems.push(`Pix clipboard: ${clip}`);
  if (!(await page.evaluate(() => document.getElementById('about').open))) problems.push('Pix copy closed the About sheet');
  await page.keyboard.press('Escape');
  // the dialog's close event can wait for a slow frame on SwiftShader: poll, don't sleep
  await page.waitForFunction(() => !document.getElementById('about').open, null, { timeout: 5000 })
    .catch(() => problems.push('Esc did not close the About sheet'));
  await page.waitForFunction(() => document.getElementById('toast').parentNode === document.body, null, { timeout: 5000 })
    .catch(async () => problems.push(`toast not back in the body after closing the sheet (in ${await page.evaluate(() => document.getElementById('toast').parentNode?.id || 'body?')})`));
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
    const privEn = (await page.textContent('#privacy-note'))?.trim();
    if (privEn !== 'Anonymous stats, no cookies') problems.push(`EN privacy note: ${privEn}`);
    const aboutEn = await page.textContent('#about');
    if (!/Simulated cars/.test(aboutEn ?? '')) problems.push('EN About sheet missing Simulated cars credit');
    console.log('?b= link', en);
  } catch (e) {
    problems.push(`place panel: ${e.message}`);
  }
}
// ---- search (#43): `/` opens the sheet; "matriz" lists the Igreja Matriz; picking it with the
// keyboard opens the place panel and sets ?b=; Esc closes the sheet; ?list= opens a shared list.
// Input is paced by rendered frames (like the double click above): on SwiftShader in CI the map
// runs at ~6 fps and the main thread is busy, so each key waits for a frame.
if (!debug) {
  const nextFrame = () => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => setTimeout(r, 0))));
  const typeSlowly = async (text) => {
    for (const ch of text) {
      await page.keyboard.type(ch);
      await nextFrame();
    }
  };
  try {
    await page.goto(`http://127.0.0.1:${port}/?lang=pt&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForTimeout(1000);
    if (!(await page.isVisible('#search-btn'))) problems.push('#search-btn not visible');
    if (await page.evaluate(() => document.getElementById('search').open)) problems.push('search open before asked');
    await page.evaluate(() => document.getElementById('bevy').focus());
    await nextFrame();
    await page.keyboard.press('/');
    await page.waitForSelector('#search[open]', { timeout: 5000 });
    if (!(await page.evaluate(() => document.activeElement?.id === 'search-input'))) problems.push('search input not focused');
    // the empty state: the curated list, Matriz first
    await page.waitForSelector('#search-results [role=option]', { timeout: 10_000 });
    const first = await page.textContent('#search-results [role=option] .nm');
    if (first !== 'Igreja Matriz de Santana') problems.push(`Lugares list starts with: ${first}`);
    await typeSlowly('matriz');
    await page.waitForFunction(() => document.querySelector('#search-results [role=option] .nm')?.textContent === 'Igreja Matriz de Santana'
      && !document.querySelector('#search-results .grp'), null, { timeout: 5000 });
    await page.keyboard.press('ArrowDown');
    await nextFrame();
    const sel = await page.evaluate(() => {
      const i = document.getElementById('search-input');
      return { ad: i.getAttribute('aria-activedescendant'), on: document.querySelector('[role=option][aria-selected=true] .nm')?.textContent, exp: i.getAttribute('aria-expanded') };
    });
    if (sel.on !== 'Igreja Matriz de Santana' || !sel.ad || sel.exp !== 'true') problems.push(`arrow key selection: ${JSON.stringify(sel)}`);
    await page.keyboard.press('Enter');
    await page.waitForSelector('#place[open]', { timeout: 10_000 });
    if (await page.evaluate(() => document.getElementById('search').open)) problems.push('search still open after picking');
    const name = await page.textContent('#place-title');
    if (name !== 'Igreja Matriz de Santana') problems.push(`search pick opened: ${name}`);
    await page.waitForFunction(() => /[?&]b=w444654386(&|$)/.test(location.search) && /[?&]view=/.test(location.search), null, { timeout: 8000 })
      .catch(async () => problems.push(`search pick URL: ${await page.evaluate(() => location.search)}`));
    console.log('search pick', name, await page.evaluate(() => location.search));

    // the button opens it too; Esc closes it and gives focus back to the button, and leaves the
    // place panel alone
    await page.click('#search-btn');
    await page.waitForSelector('#search[open]', { timeout: 5000 });
    await nextFrame();
    // Tab stays in the sheet: back from the input wraps to its last control, forward to the input
    await page.keyboard.press('Shift+Tab');
    await nextFrame();
    const back = await page.evaluate(() => document.getElementById('search').contains(document.activeElement) && document.activeElement.id !== 'search-input');
    await page.keyboard.press('Tab');
    await nextFrame();
    const fwd = await page.evaluate(() => document.activeElement?.id);
    if (!back || fwd !== 'search-input') problems.push(`search Tab trap: back ${back}, forward ${fwd}`);
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => !document.getElementById('search').open, null, { timeout: 3000 })
      .catch(() => problems.push('Esc did not close the search'));
    await nextFrame();
    if (!(await page.evaluate(() => document.activeElement?.id === 'search-btn'))) problems.push(`focus after Esc: ${await page.evaluate(() => document.activeElement?.id)}`);
    if (!(await page.evaluate(() => document.getElementById('place').open))) problems.push('Esc in the search also closed the place panel');

    // ?list= opens the shared list on load (in English), above the curated one
    await page.goto(`http://127.0.0.1:${port}/?list=n4371192397,w444654386,w0&lang=en&${query.replace(/^\?/, '')}`);
    await page.waitForSelector('#search[open]', { timeout: 90_000 });
    await page.waitForSelector('#search-results [role=option]', { timeout: 10_000 });
    const groups = await page.$$eval('#search-results .grp .h', (els) => els.map((e) => e.textContent));
    const names = await page.$$eval('#search-results [role=option] .nm', (els) => els.map((e) => e.textContent));
    if (groups[0] !== 'Shared list' || groups[1] !== 'Places') problems.push(`?list= groups: ${groups}`);
    if (names[0] !== 'Cama do Anchieta' || names[1] !== 'Parish Church of Santana') problems.push(`?list= names: ${names.slice(0, 3)}`);
    if (!(await page.isVisible('#search-results .note'))) problems.push('?list= with an unknown id: no note');
    console.log('?list=', groups, names.slice(0, 2));

    // a pick while the camera is still easing (here: back to Centro) lands on the result
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => !document.getElementById('search').open, null, { timeout: 3000 });
    await page.evaluate(() => document.getElementById('bevy').focus());
    await page.keyboard.press('0');
    await page.keyboard.press('/');
    await page.waitForSelector('#search[open]', { timeout: 5000 });
    await typeSlowly('praia do sonho');
    await page.waitForFunction(() => document.querySelector('#search-results [role=option] .nm')?.textContent === 'Praia do Sonho', null, { timeout: 5000 });
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => /[?&]view=519\d\d,173\d\d,/.test(location.search), null, { timeout: 10_000 })
      .catch(async () => problems.push(`pick while easing: ${await page.evaluate(() => location.search)}`));
    if (!(await page.isVisible('#pin'))) problems.push('no pin on a picked beach');
    console.log('pick while easing', await page.evaluate(() => location.search));
  } catch (e) {
    problems.push(`search: ${e.message}`);
  }
}
// ---- day / night (#59): `?time=` lights the map for that moment. At noon the map is as drawn;
// at night the drawn map is darker and bluer, while the chrome (the zoom buttons) is not tinted.
// With ?debug=1 the stats also report the sun's elevation and the tint.
{
  // mean sRGB of a screenshot region, decoded by the browser
  const meanOf = async (clip) => {
    const png = (await page.screenshot({ clip })).toString('base64');
    return page.evaluate(async (b64) => {
      const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = new OffscreenCanvas(img.width, img.height).getContext('2d');
      c.drawImage(img, 0, 0);
      const d = c.getImageData(0, 0, img.width, img.height).data;
      const m = [0, 0, 0];
      for (let i = 0; i < d.length; i += 4) for (let k = 0; k < 3; k++) m[k] += d[i + k];
      return m.map((v) => v / (d.length / 4));
    }, png);
  };
  const shotAt = async (time) => {
    await page.goto(`http://127.0.0.1:${port}/?view=57792,15680,1&time=${time}&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.marks.viewport_complete, null, { timeout: 30_000 }).catch(() => {});
    await page.waitForTimeout(1500);
    const box = await page.locator('#zoom-in').boundingBox();
    return {
      map: await meanOf({ x: 350, y: 250, width: 200, height: 200 }),
      chrome: await meanOf({ x: box.x + 2, y: box.y + 2, width: box.width - 4, height: box.height - 4 }),
      light: debug ? await page.evaluate(() => window.itaverso.lightDebug()) : null,
    };
  };
  try {
    const noon = await shotAt('2026-12-24T12:00-03:00');
    const night = await shotAt('2026-12-24T22:00-03:00');
    const lum = (c) => c[0] + c[1] + c[2];
    if (!(lum(night.map) < lum(noon.map) * 0.85)) problems.push(`night map not darker: ${noon.map} -> ${night.map}`);
    if (!(night.map[2] / night.map[0] > (noon.map[2] / noon.map[0]) * 1.1)) problems.push(`night map not bluer: ${noon.map} -> ${night.map}`);
    // the buttons are frosted glass, so a little of the darker map shows through: allow that,
    // but nothing like the map's change
    if (noon.chrome.some((v, k) => Math.abs(v - night.chrome[k]) > 10)) problems.push(`chrome tinted: ${noon.chrome} -> ${night.chrome}`);
    if (debug) {
      if (!(noon.light?.elev > 80 && noon.light.tint.every((v) => v === 1))) problems.push(`noon light: ${JSON.stringify(noon.light)}`);
      if (!(night.light?.elev < -20 && night.light.tint[2] > night.light.tint[0])) problems.push(`night light: ${JSON.stringify(night.light)}`);
    }
    console.log('day/night', JSON.stringify({ noon, night }));
  } catch (e) {
    problems.push(`day/night: ${e.message}`);
  }
}

// ---- weather (#60): with no weather the sky layers stay hidden (the map is as before);
// `?weather=rain,wind,fog,clouds` turns on the ground layer (shadows, fog, rain darkening) and the
// air layer (streaks, specks), and under prefers-reduced-motion only the static ground layer
// stays. Needs ?debug=1 for the stats; a shader that fails to compile shows up in the log.
if (debug) {
  const skyAt = async (extra) => {
    await page.goto(`http://127.0.0.1:${port}/?view=57792,15680,4&time=2026-12-24T12:00-03:00${extra}&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.skyDebug(), null, { timeout: 10_000 });
    await page.waitForTimeout(800);
    return page.evaluate(() => window.itaverso.skyDebug());
  };
  try {
    const none = await skyAt('');
    if (none.ground || none.air || none.mask) problems.push(`sky drawn with no weather: ${JSON.stringify(none)}`);
    const all = await skyAt('&weather=rain,wind,fog,clouds');
    if (!(all.ground && all.air && all.mask && all.rain > 0.1 && all.wind > 1.5)) problems.push(`?weather= sky: ${JSON.stringify(all)}`);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const still = await skyAt('&weather=rain,wind,fog,clouds');
    if (!(still.reduced && still.ground && !still.air)) problems.push(`reduced-motion sky: ${JSON.stringify(still)}`);
    console.log('weather', JSON.stringify({ none, all, still }));
  } catch (e) {
    problems.push(`weather: ${e.message}`);
  } finally {
    // never leave the rest of the run in reduced motion
    await page.emulateMedia({ reducedMotion: null });
  }
}

// ---- tide (#61): with no sea level the tide layer stays hidden; `?tide=-0.6` (and
// `?tide=-0.6,1.4` with a wave height) draws the edge on the beaches with moving foam, a bad value
// is ignored, low and high tide draw differently on the beach, and under prefers-reduced-motion
// the foam stands still. The About sheet always carries the "not for navigation" note.
if (debug) {
  // the Centro beach (Praia dos Pescadores), its OSM shoreline mid-screen
  const BEACH = '52046,17260,1';
  const tideAt = async (extra) => {
    await page.goto(`http://127.0.0.1:${port}/?view=${BEACH}&time=2026-12-24T12:00-03:00${extra}&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.tideDebug(), null, { timeout: 10_000 });
    await page.waitForFunction(() => window.itaverso.marks.viewport_complete, null, { timeout: 30_000 }).catch(() => {});
    await page.waitForTimeout(1200);
    return page.evaluate(() => window.itaverso.tideDebug());
  };
  // grey levels of the middle of the screen, decoded by the browser
  const grab = async () => {
    const vp = page.viewportSize();
    const png = (await page.screenshot({ clip: { x: vp.width / 2 - 150, y: vp.height / 2 - 150, width: 300, height: 300 } })).toString('base64');
    return page.evaluate(async (b64) => {
      const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${b64}`)).blob());
      const c = new OffscreenCanvas(img.width, img.height).getContext('2d');
      c.drawImage(img, 0, 0);
      const d = c.getImageData(0, 0, img.width, img.height).data;
      const g = [];
      for (let i = 0; i < d.length; i += 16) g.push(d[i] + d[i + 1] + d[i + 2]);
      return g;
    }, png);
  };
  try {
    const none = await tideAt('');
    if (none.on || none.target !== null) problems.push(`tide drawn with no sea level: ${JSON.stringify(none)}`);
    const note = await page.evaluate(() => document.getElementById('tide-note')?.textContent);
    if (!/^(Maré: modelo Open-Meteo, não serve para navegação|Tide: Open-Meteo model, not for navigation)$/.test(note ?? '')) problems.push(`tide note: ${JSON.stringify(note)}`);
    if (!(await page.evaluate(() => document.getElementById('tide-now').hidden))) problems.push('tide level shown with no tide');
    const bad = await tideAt('&tide=lots');
    if (bad.on || bad.fixed) problems.push(`?tide=lots: ${JSON.stringify(bad)}`);
    const low = await tideAt('&tide=-0.6');
    if (!(low.on && low.fixed && Math.abs(low.target + 0.6) < 1e-3 && Math.abs(low.level + 0.6) < 1e-3 && low.wave === 1 && low.edge_m < -20 && low.lines >= 3)) problems.push(`?tide=-0.6: ${JSON.stringify(low)}`);
    await page.waitForTimeout(700); // the stats come every 0.5 s
    const later = await page.evaluate(() => window.itaverso.tideDebug());
    if (later.phase === low.phase) problems.push(`tide foam does not move: ${JSON.stringify([low, later])}`);
    const now = await page.evaluate(() => { const el = document.getElementById('tide-now'); return el && !el.hidden ? el.textContent : null; });
    if (!/^(Agora|Now) −0[,.]60 m$/.test(now ?? '')) problems.push(`tide level in the About sheet: ${JSON.stringify(now)}`);
    const waves = await tideAt('&tide=-0.6,1.4');
    if (!(waves.on && Math.abs(waves.wave - 1.4) < 1e-3 && waves.foam_m > low.foam_m && waves.period_s < low.period_s)) problems.push(`?tide=-0.6,1.4: ${JSON.stringify(waves)}`);
    // low and high tide look different on the beach
    await tideAt('&tide=-0.8,0');
    const a = await grab();
    await tideAt('&tide=0.8,0');
    const b = await grab();
    const changed = a.filter((v, i) => Math.abs(v - b[i]) > 24).length / a.length;
    if (!(changed > 0.05)) problems.push(`low and high tide look the same (${(changed * 100).toFixed(1)}% of the beach changed)`);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const still = await tideAt('&tide=-0.6,1.4');
    await page.waitForTimeout(600);
    const still2 = await page.evaluate(() => window.itaverso.tideDebug());
    if (!(still.reduced && still.on && still.phase === still2.phase)) problems.push(`reduced-motion tide: ${JSON.stringify([still, still2])}`);
    console.log('tide', JSON.stringify({ none, low, waves, still, changed: +changed.toFixed(3) }));
  } catch (e) {
    problems.push(`tide: ${e.message}`);
  } finally {
    await page.emulateMedia({ reducedMotion: null });
  }

  // ---- landmarks & easter eggs (#79): time- and place-gated moments + Cama de Anchieta legend
  const eggAt = async (view, time, waitMs = 900) => {
    await page.goto(`http://127.0.0.1:${port}/?view=${view}&time=${encodeURIComponent(time)}&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.eggsDebug(), null, { timeout: 10_000 });
    await page.waitForTimeout(waitMs);
    return page.evaluate(() => window.itaverso.eggsDebug());
  };
  try {
    const plain = await eggAt('57792,15680,2', '2026-05-12T14:00-03:00');
    if (plain.sant_ana || plain.sant_ana_crowd || plain.morning_boats || plain.reveillon || plain.boats?.length || plain.fireworks) {
      problems.push(`easter eggs shown outside their time window: ${JSON.stringify(plain)}`);
    }

    const cama = await eggAt('49751,17593,3', '2026-05-12T14:00-03:00');
    if (!cama.cama_visible || !Array.isArray(cama.cama_at)) {
      problems.push(`Cama de Anchieta not visible at Praia dos Sonhos: ${JSON.stringify(cama)}`);
    } else {
      await tapAt(cama.cama_at[0], cama.cama_at[1]);
      await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
        .catch(() => problems.push('a tap on Cama de Anchieta did not open the panel'));
      const cp = await page.evaluate(() => ({
        t: document.getElementById('place-title').textContent,
        sum: document.getElementById('place-summary').textContent,
        wiki: document.getElementById('place-wiki').getAttribute('href'),
        src: document.getElementById('place-src').innerText,
      }));
      if (cp.t !== 'Cama de Anchieta' || !/José de Anchieta/.test(cp.sum ?? '') || !/wikipedia\.org/.test(cp.wiki ?? '') || !/Wikidata/.test(cp.src ?? '')) {
        problems.push(`Cama de Anchieta panel: ${JSON.stringify(cp)}`);
      }
      await page.keyboard.press('Escape');
    }

    const santAna = await eggAt('57720,15620,1.5', '2026-07-26T16:00-03:00');
    if (!santAna.sant_ana || !santAna.sant_ana_crowd || santAna.reveillon) {
      problems.push(`Festa de Sant'Ana missing on feast day: ${JSON.stringify(santAna)}`);
    }

    const boats = await eggAt('56100,16800,3', '2026-12-24T06:15-03:00');
    if (!boats.morning_boats || !boats.boats?.length) {
      problems.push(`morning boats missing at 06:15: ${JSON.stringify(boats)}`);
    } else {
      const b = (await page.evaluate(() => window.itaverso.eggsDebug()))?.boats?.[0] ?? boats.boats[0];
      await tapAt(b.at[0], b.at[1]);
      await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
        .catch(() => problems.push('a tap on a simulated morning boat did not open the panel'));
      const bp = await page.evaluate(() => ({
        t: document.getElementById('place-title').textContent,
        f: document.getElementById('place-facts').innerText,
        src: document.getElementById('place-src').innerText,
      }));
      if (!/(simulado|Simulated)/i.test(bp.f ?? '') || /aisstream\.io/.test(bp.src ?? '')) {
        problems.push(`simulated boat panel wrong attribution: ${JSON.stringify(bp)}`);
      }
      await page.keyboard.press('Escape');
    }

    const rev = await eggAt('57500,16600,4', '2027-01-01T00:02-03:00');
    if (!rev.reveillon || !(rev.fireworks > 0)) {
      problems.push(`Réveillon fireworks missing at 00:02: ${JSON.stringify(rev)}`);
    }
    console.log('easter eggs OK', JSON.stringify({ santAna: santAna.sant_ana, boats: boats.boats.length, fireworks: rev.fireworks }));
  } catch (e) {
    problems.push(`easter_eggs: ${e.message}`);
  }
}

// ---- beach life (#67): crowded on a sunny Jan Saturday, almost nobody on a rainy June Tuesday, empty at night
if (debug) {
  const SONHOS = '51900,17080,1.2';
  const beachAt = async (time, extra, wantDate) => {
    await page.goto(`http://127.0.0.1:${port}/?view=${SONHOS}&time=${time}${extra}&${query.replace(/^\?/, '')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.marks.viewport_complete, null, { timeout: 30_000 }).catch(() => {});
    await page.waitForFunction((d) => window.itaverso.beachDebug()?.date === d, wantDate, { timeout: 10_000 });
    await page.waitForTimeout(800);
    return page.evaluate(() => window.itaverso.beachDebug());
  };
  try {
    const jan = await beachAt('2027-01-16T12:00-03:00', '', '2027-01-16');
    if (!(jan.sonhos >= 100 && jan.umbrellas >= 100 && jan.kiosks >= 10 && jan.total <= 1000)) {
      problems.push(`Jan sunny Saturday beach life: ${JSON.stringify(jan)}`);
    }
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-beach-jan.png') });
    const june = await beachAt('2027-06-15T12:00-03:00', '&weather=rain,wind,clouds', '2027-06-15');
    if (!(june.umbrellas === 0 && june.kiosks === 0 && june.sonhos <= 5 && june.total <= 25)) {
      problems.push(`June rainy Tuesday beach life: ${JSON.stringify(june)}`);
    }
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-beach-june.png') });
    const night = await beachAt('2027-01-16T22:00-03:00', '', '2027-01-16');
    if (night.total !== 0) problems.push(`night beach life not empty: ${JSON.stringify(night)}`);
    console.log('beach life', JSON.stringify({ jan, june, night }));
  } catch (e) {
    problems.push(`beach life: ${e.message}`);
  }
}

const checkPrivacyStorage = async () => {
  const cookies = await page.context().cookies();
  if (cookies.length) problems.push(`unexpected cookies: ${JSON.stringify(cookies)}`);
  const storageKeys = await page.evaluate(() => {
    try { return Object.keys(localStorage); } catch { return []; }
  });
  const extraKeys = storageKeys.filter((k) => k !== 'itaverso.lang');
  if (extraKeys.length) problems.push(`unexpected localStorage keys: ${JSON.stringify(extraKeys)}`);
};
await checkPrivacyStorage();

// ---- depth occlusion (#68): graceful off without depth/, hermetic occlusion on with depth/
const hasDepth = existsSync(join(dist, 'assets/tiles/depth/manifest.txt'));
if (!hasDepth && depthRequests.length) {
  problems.push(`unexpected depth requests without depth manifest: ${JSON.stringify(depthRequests)}`);
}
if (debug) {
  const occNow = await page.evaluate(() => window.itaverso.occlusionDebug());
  if (hasDepth) {
    if (!occNow?.active) problems.push(`expected active depth occlusion when depth manifest present: ${JSON.stringify(occNow)}`);
  } else if (occNow && (occNow.active || occNow.visible !== 0 || occNow.requested !== 0)) {
    problems.push(`unexpected depth activity without depth manifest: ${JSON.stringify(occNow)}`);
  }

  // Hermetic WebGL2 depth-occlusion check (#68): 44-byte 256x256 lossless WebP (surface 15m, ground 2m)
  const DEPTH_TILE_WEBP = Buffer.from('UklGRiQAAABXRUJQVlA4TBgAAAAv/8A/AAfQ3uhI/wMAivT/P0X0P/W//wA=', 'base64');
  const occPage = await browser.newPage({ viewport: { width: 900, height: 700 }, deviceScaleFactor: 1 });
  occPage.on('pageerror', (e) => problems.push(`occ pageerror: ${e.message}`));
  occPage.on('console', (m) => {
    if (/failed to process shader/.test(m.text())) problems.push(`occ shader: ${m.text().slice(0, 300)}`);
    if (m.type() === 'error') problems.push(`occ console.error: ${m.text()}`);
  });
  await occPage.route('**/assets/tiles/manifest.txt', async (route) => {
    const man = await readFile(join(dist, 'assets/tiles/manifest.txt'), 'utf8');
    const patched = /^# depth /m.test(man) ? man : `# depth depth/manifest.txt\n${man}`;
    await route.fulfill({ status: 200, contentType: 'text/plain; charset=utf-8', body: patched });
  });
  await occPage.route('**/assets/tiles/depth/manifest.txt', (route) =>
    route.fulfill({
      status: 200,
      contentType: 'text/plain; charset=utf-8',
      body: '# depth-tile-px 256\n5 14 3 fixture\n6 28 7 fixture\n7 56 15 fixture\n8 112 30 fixture\n',
    }),
  );
  await occPage.route('**/assets/tiles/depth/**/*.webp', (route) =>
    route.fulfill({ status: 200, contentType: 'image/webp', body: DEPTH_TILE_WEBP }),
  );
  const captureCenterRgba = async () => {
    const png = await occPage.screenshot({ clip: { x: 430, y: 330, width: 40, height: 40 }, type: 'png' });
    const b64 = png.toString('base64');
    return occPage.evaluate(async (dataB64) => {
      const img = new Image();
      img.src = `data:image/png;base64,${dataB64}`;
      await img.decode();
      const c = document.createElement('canvas');
      c.width = img.width; c.height = img.height;
      const ctx = c.getContext('2d');
      ctx.drawImage(img, 0, 0);
      return Array.from(ctx.getImageData(0, 0, c.width, c.height).data);
    }, b64);
  };
  const countDiffPixels = (a, b, tol = 24) => {
    let diff = 0;
    for (let i = 0; i < a.length && i < b.length; i += 4) {
      if (Math.max(Math.abs(a[i] - b[i]), Math.abs(a[i + 1] - b[i + 1]), Math.abs(a[i + 2] - b[i + 2])) >= tol) {
        diff++;
      }
    }
    return diff;
  };
  const occQuery = 'backend=webgl2&debug=1&time=2026-12-08T12:00-03:00&weather=clear&view=57792,15670,1.5';

  await occPage.goto(`http://127.0.0.1:${port}/?${occQuery}&occlusion=0`);
  await occPage.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
  await occPage.waitForFunction(() => window.itaverso.marks?.viewport_complete != null, null, { timeout: 10_000 }).catch(() => {});
  await occPage.waitForTimeout(1200);
  const baseRgba = await captureCenterRgba();

  await occPage.goto(`http://127.0.0.1:${port}/?${occQuery}&occlusion=0&probe=57792,15670`);
  await occPage.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
  await occPage.waitForFunction(() => window.itaverso.marks?.viewport_complete != null, null, { timeout: 10_000 }).catch(() => {});
  await occPage.waitForTimeout(1200);
  const offRgba = await captureCenterRgba();

  await occPage.goto(`http://127.0.0.1:${port}/?${occQuery}&probe=57792,15670`);
  await occPage.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
  await occPage.waitForFunction(() => window.itaverso.marks?.viewport_complete != null, null, { timeout: 10_000 }).catch(() => {});
  await occPage.waitForFunction(() => (window.itaverso.occlusionDebug()?.visible ?? 0) > 0, null, { timeout: 15_000 })
    .catch(() => problems.push('depth occlusion tiles did not become visible in Matriz smoke test'));
  await occPage.waitForTimeout(1200);
  const onRgba = await captureCenterRgba();

  const diffOff = countDiffPixels(offRgba, baseRgba);
  const diffOn = countDiffPixels(onRgba, baseRgba);
  if (diffOff < 16) problems.push(`occlusion=0 probe expected visible in Matriz test, got ${diffOff} changed px`);
  if (diffOn !== 0) problems.push(`occlusion=1 behind 15m roof expected 0 changed px vs baseline, got ${diffOn}px`);
  await occPage.close();
  console.log('occlusion smoke OK', { diffOff, diffOn });

  // ---- adaptive low-end phone tier (#70): caps browser 3x DPR to 2x & sets tier=low
  const lowCtx = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 3 });
  const lowPage = await lowCtx.newPage();
  lowPage.on('pageerror', (e) => problems.push(`tier pageerror: ${e.message}`));
  await lowPage.goto(`http://127.0.0.1:${port}/?backend=webgl2&debug=1&tier=low`);
  await lowPage.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
  await lowPage.waitForFunction(() => window.itaverso.tierDebug() === 'low', null, { timeout: 15_000 })
    .catch(() => problems.push('tierDebug did not report low'));
  const lowStats = await lowPage.evaluate(() => ({
    deviceTier: window.itaverso.deviceTier(),
    tierDebug: window.itaverso.tierDebug(),
    hud: document.getElementById('hud')?.textContent ?? '',
  }));
  if (lowStats.deviceTier !== 'low' || lowStats.tierDebug !== 'low' || !/tier low/.test(lowStats.hud) || !/@2x/.test(lowStats.hud)) {
    problems.push(`tier=low unexpected HUD/stats: ${JSON.stringify(lowStats)}`);
  }
  await lowCtx.close();
  console.log('tier smoke OK');
}

// ---- live layers (#155): itaverso-server --demo, markers, interpolation, seq gap, reconnect
if (debug && process.env.SMOKE_LIVE !== '0') {
  const repo = resolve(fileURLToPath(new URL('../../..', import.meta.url)));
  let bin = process.env.LIVE_SERVER_BIN;
  if (!bin) {
    console.log('building itaverso-server');
    const b = spawnSync('cargo', ['build', '--quiet', '-p', 'itaverso-server'], { cwd: repo, stdio: 'inherit' });
    if (b.status !== 0) problems.push(`cargo build -p itaverso-server failed (${b.status})`);
    bin = join(process.env.CARGO_TARGET_DIR || join(repo, 'target'), 'debug', 'itaverso-server');
  }
  const livePort = await new Promise((r) => { const s = createServer().listen(0, () => { const p = s.address().port; s.close(() => r(p)); }); });
  const startServer = () => spawn(bin, ['--demo'], {
    env: {
      ...process.env,
      ITAVERSO_ADDR: `127.0.0.1:${livePort}`,
      ITAVERSO_BUSES_TIME: process.env.ITAVERSO_BUSES_TIME || '2026-12-07T07:30:00-03:00',
      RUST_LOG: 'warn',
    },
    stdio: ['ignore', 'inherit', 'inherit'],
  });
  const healthy = async (ms) => {
    const until = Date.now() + ms;
    while (Date.now() < until) {
      const ok = await new Promise((r) => httpGet(`http://127.0.0.1:${livePort}/healthz`, (res) => { res.resume(); r(res.statusCode === 200); }).on('error', () => r(false)));
      if (ok) return true;
      await new Promise((r) => setTimeout(r, 100));
    }
    return false;
  };
  const stopServer = (p) => new Promise((r) => { if (p.exitCode != null) { r(); return; } p.once('exit', r); p.kill('SIGTERM'); });
  let srv = startServer();
  const liveStats = () => page.evaluate(() => window.itaverso.liveDebug()?.stats ?? null);
  // the stats come twice a second: poll for a condition on them
  const waitLive = async (fn, timeout) => {
    const until = Date.now() + timeout;
    for (;;) {
      const s = await liveStats();
      if (s && fn(s)) return s;
      if (Date.now() > until) throw new Error(`timeout: ${JSON.stringify(s)}`);
      await page.waitForTimeout(50);
    }
  };
  try {
    if (!(await healthy(20_000))) throw new Error('itaverso-server --demo did not answer /healthz');
    liveExpected = true;
    // centred off the Matriz over the sea, where the demo fishing boat circles (canvas ~(0, 3600)),
    // without the benchmark sprites so the screenshot shows the markers
    const lq = new URLSearchParams(query);
    lq.delete('n');
    lq.set('live', `ws://127.0.0.1:${livePort}/ws`);
    lq.set('view', '57900,19000,2');
    const liveQ = `?${lq.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`;
    await page.goto(`http://127.0.0.1:${port}/${liveQ}`);
    await page.waitForFunction(() => window.itaverso?.marks?.first_frame, null, { timeout: 90_000 });
    const t0 = await page.evaluate(() => window.itaverso.marks.first_frame);
    await waitLive((s) => s.entities > 0 && s.moving > 0 && s.weather, 30_000);
    const tIn = await page.evaluate(() => performance.now());
    // within 2 s of the first frame (the wasm subscribes on it)
    if (tIn - t0 > 2000) problems.push(`live entities took ${Math.round(tIn - t0)} ms after the first frame (> 2000)`);
    const a = await liveStats();
    // markers move between the server's 1 Hz reports. Look again every 250 ms for up to 5 s:
    // on CI's software renderer (a few fps) two looks a fixed 750 ms apart could land on the
    // same frame and read the same position (run 46224335969, attempt 1)
    let b = a;
    for (let k = 0; k < 20; k++) {
      await page.waitForTimeout(250);
      b = await liveStats();
      if (b.probe && a.probe && b.probe.id === a.probe.id && Math.hypot(b.probe.x - a.probe.x, b.probe.y - a.probe.y) >= 0.05) break;
    }
    if (!a.probe || !b.probe || a.probe.id !== b.probe.id) problems.push(`live probe: ${JSON.stringify([a.probe, b.probe])}`);
    else if (Math.hypot(b.probe.x - a.probe.x, b.probe.y - a.probe.y) < 0.05) problems.push(`live marker did not move in 5 s: ${JSON.stringify([a.probe, b.probe])}`);
    console.log('live', `${Math.round(tIn - t0)} ms after the first frame`, JSON.stringify(b));
    // weather (#60): the demo's cloud mask is drawn, and the About sheet gives its image time
    const sky = await page.evaluate(() => window.itaverso.skyDebug());
    if (!(sky?.mask && sky.ground && sky.image_ms > 0)) problems.push(`demo sky: ${JSON.stringify(sky)}`);
    const sat = await page.evaluate(() => { const el = document.getElementById('sat-time'); return el && !el.hidden ? el.textContent : null; });
    if (!/^(Imagem de satélite das|Satellite image) \d\d:\d\d$/.test(sat ?? '')) problems.push(`satellite note: ${JSON.stringify(sat)}`);
    console.log('sky', JSON.stringify(sky), sat);
    // tide (#61): the demo's sea level draws the edge, and the About sheet gives the level
    const tide = await page.evaluate(() => window.itaverso.tideDebug());
    if (!(tide?.on && !tide.fixed && Number.isFinite(tide.target))) problems.push(`demo tide: ${JSON.stringify(tide)}`);
    const tideNow = await page.evaluate(() => { const el = document.getElementById('tide-now'); return el && !el.hidden ? el.textContent : null; });
    if (!/^(Agora|Enchendo ·|Vazando ·|Now|Rising ·|Falling ·) [−+]?\d[,.]\d\d m$/.test(tideNow ?? '')) problems.push(`demo tide note: ${JSON.stringify(tideNow)}`);
    console.log('tide', JSON.stringify(tide), tideNow);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-live.png') });

    // a lost Delta: the next one shows a seq gap, the viewer resubscribes, a fresh Snapshot comes
    const before = await liveStats();
    await page.evaluate(() => window.itaverso.liveDropNext());
    await waitLive((s) => s.gaps > before.gaps && s.snapshots > before.snapshots && s.seq != null, 10_000)
      .catch((e) => problems.push(`seq gap did not bring a Snapshot: ${e.message}`));

    // kill and restart the server: the page reconnects by itself (Error Closing, then backoff)
    const c0 = await page.evaluate(() => window.itaverso.liveDebug().socket.opens);
    const snaps = (await liveStats()).snapshots;
    liveRestarting = true;
    await stopServer(srv);
    await page.waitForFunction(() => window.itaverso.liveDebug().socket.conn === 0, null, { timeout: 5000 })
      .catch(() => problems.push('socket still open after the server stopped'));
    await page.waitForTimeout(1500);
    srv = startServer();
    if (!(await healthy(20_000))) throw new Error('itaverso-server did not come back');
    await page.waitForFunction((n) => window.itaverso.liveDebug().socket.opens > n, c0, { timeout: 30_000 });
    liveRestarting = false;
    await waitLive((s) => s.conn > 0 && s.snapshots > snaps && s.entities > 0, 10_000)
      .catch((e) => problems.push(`no Snapshot after reconnect: ${e.message}`));
    console.log('live reconnect', JSON.stringify(await page.evaluate(() => window.itaverso.liveDebug())));

    // ---- live aircraft (#58): the demo flies one of each sprite group. Visit where they fly,
    // check each drawn plane's group against its type designator, that plane and shadow are
    // both on screen, that a tap on a plane opens the panel, and take day / night screenshots.
    const EXPECT = { e48001: 'narrow', e48002: 'light', e48003: 'heli', e48004: 'turboprop', e48005: 'wide', e48006: 'unknown' };
    const planes = () => page.evaluate(() => window.itaverso.planesDebug());
    const seen = {};
    const visit = async (view, time) => {
      const vq = new URLSearchParams(lq);
      vq.set('view', view);
      if (time) vq.set('time', time);
      await page.goto(`http://127.0.0.1:${port}/?${vq.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`);
      await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
      await waitLive((s) => s.entities > 0, 15_000).catch(() => {});
      await page.waitForTimeout(2500);
      const p = await planes();
      // the group is checked on every aircraft in the store; "seen" counts only drawn sprites
      for (const d of [...(p?.list ?? []), ...(p?.all ?? [])]) {
        const want = EXPECT[d.id.slice(-6)];
        if (want && d.g !== want) problems.push(`plane ${d.id} drawn as ${d.g}, expected ${want}`);
      }
      for (const d of p?.list ?? []) seen[d.g] = true;
      return p;
    };
    // the helicopter circles the beach by the Matriz at 150 m, the untyped one inland at
    // 2,000 m (pyramid px from tools/grid for the demo paths)
    const HELI = '57291,17208,6';
    const vp = page.viewportSize();
    let p = await visit(HELI);
    const on = (q) => q[0] >= 0 && q[0] <= vp.width && q[1] >= 0 && q[1] <= vp.height;
    const heli = p?.list.find((d) => d.g === 'heli');
    if (!heli) problems.push(`no helicopter drawn at ${HELI}: ${JSON.stringify(p)}`);
    else {
      if (!on(heli.plane) || !on(heli.shadow)) problems.push(`plane or shadow off screen: ${JSON.stringify(heli)}`);
      if (!(heli.shadow[1] > heli.plane[1])) problems.push(`plane not above its shadow: ${JSON.stringify(heli)}`);
      // a tap on it opens the place panel with its callsign, type and altitude
      const now = (await planes())?.list.find((d) => d.g === 'heli') ?? heli;
      await tapAt(now.plane[0], now.plane[1]);
      await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
        .catch(() => problems.push('a tap on a plane did not open the panel'));
      const panel = await page.evaluate(() => ({ t: document.getElementById('place-title').textContent, k: document.getElementById('place-kind').textContent, f: document.getElementById('place-facts').innerText, src: document.getElementById('place-src').innerText }));
      if (panel.t !== 'PRHEL' || !/AS50/.test(panel.f) || !/150 m/.test(panel.f) || !/adsb\.fi/.test(panel.src)) problems.push(`plane panel: ${JSON.stringify(panel)}`);
      console.log('plane panel', JSON.stringify(panel));
      await page.keyboard.press('Escape');
    }
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-planes.png') });
    // the trainer (SDIM) and the jets mostly fly outside the drawn map, where the view can't go
    await visit('55594,11814,10');
    // the untyped plane circles ~1.3 km around this view's centre (5 min a lap), so it can be
    // outside a ~2 km view for part of the lap: look again for up to 3 min before failing
    for (let k = 0; k < 36 && !seen.unknown; k++) {
      await page.waitForTimeout(5000);
      for (const d of (await planes())?.list ?? []) seen[d.g] = true;
    }
    if (!seen.heli || !seen.unknown) problems.push(`demo planes not all seen: ${JSON.stringify(seen)}`);
    // day and night: the planes and shadows take the map's tint (#59)
    await visit(HELI, '2026-12-24T12:00-03:00');
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-planes-day.png') });
    await visit(HELI, '2026-12-24T22:00-03:00');
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-planes-night.png') });
    console.log('planes seen', JSON.stringify(seen));

    // ---- live vessels (#57): one of each of the 7 AIS ship-type groups in --demo, wakes only
    // when moving, no motion/no wake when at anchor (1) or moored (5), tap panel with "dados AIS de HH:MM".
    const SHIP_EXPECT = {
      '35a4e901': 'fishing', '35a4e902': 'cargo', '35a4e903': 'tanker',
      '35a4e904': 'sailing', '35a4e905': 'tug', '35a4e906': 'passenger', '35a4e907': 'other',
    };
    const ships = () => page.evaluate(() => window.itaverso.shipsDebug());
    const shipsSeen = {};
    const visitShips = async (view) => {
      const sq = new URLSearchParams(lq);
      sq.set('view', view);
      await page.goto(`http://127.0.0.1:${port}/?${sq.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`);
      await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
      await waitLive((s) => s.entities > 0, 15_000).catch(() => {});
      await page.waitForTimeout(2000);
      const s = await ships();
      if (s?.masked) problems.push(`demo ships masked on land: ${JSON.stringify(s)}`);
      for (const d of [...(s?.list ?? []), ...(s?.all ?? [])]) {
        const want = SHIP_EXPECT[d.id.slice(-8)];
        if (want && d.g !== want) problems.push(`ship ${d.id} drawn as ${d.g}, expected ${want}`);
        if ((d.nav === 1 || d.nav === 5) && (d.moving || d.wake)) problems.push(`stationary ship ${d.id} has motion/wake: ${JSON.stringify(d)}`);
        if (d.moving && 'wake' in d && !d.wake) problems.push(`moving ship ${d.id} missing wake: ${JSON.stringify(d)}`);
      }
      for (const d of s?.list ?? []) shipsSeen[d.g] = true;
      return s;
    };
    // Fishing, sailing, and moored vessels sit right off the Matriz
    const sMatriz = await visitShips('57700,19200,4');
    const fish = sMatriz?.list?.find((d) => d.g === 'fishing');
    if (!fish) problems.push(`no fishing boat drawn off Matriz: ${JSON.stringify(sMatriz)}`);
    else {
      const now = (await ships())?.list?.find((d) => d.g === 'fishing') ?? fish;
      await tapAt(now.at[0], now.at[1]);
      await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
        .catch(() => problems.push('a tap on a ship did not open the panel'));
      const panel = await page.evaluate(() => ({ t: document.getElementById('place-title').textContent, k: document.getElementById('place-kind').textContent, f: document.getElementById('place-facts').innerText, src: document.getElementById('place-src').innerText }));
      if (panel.t !== 'DEMO PESQUEIRO' || !/(dados AIS de|AIS data from) \d\d:\d\d/.test(panel.f) || !/aisstream\.io/.test(panel.src)) {
        problems.push(`ship panel: ${JSON.stringify(panel)}`);
      }
      console.log('ship panel', JSON.stringify(panel));
      await page.keyboard.press('Escape');
    }
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-ships.png') });
    // Anchored tanker off Praia dos Sonhos (nav_status = 1, no wake, stationary)
    const sAnch = await visitShips('47790,19380,4');
    const anch = sAnch?.list?.find((d) => d.g === 'tanker');
    if (!anch || anch.moving || anch.wake) problems.push(`anchored tanker wrong state: ${JSON.stringify(sAnch)}`);
    else {
      await tapAt(anch.at[0], anch.at[1]);
      await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
        .catch(() => problems.push('a tap on the anchored ship did not open the panel'));
      const ap = await page.evaluate(() => ({ t: document.getElementById('place-title').textContent, f: document.getElementById('place-facts').innerText }));
      if (ap.t !== 'DEMO FUNDEADO' || !/(Fundeado|At anchor)/.test(ap.f)) problems.push(`anchored panel: ${JSON.stringify(ap)}`);
      await page.keyboard.press('Escape');
    }
    if (!shipsSeen.fishing || !shipsSeen.sailing || !shipsSeen.tanker || !shipsSeen.other) {
      problems.push(`demo ships not all seen: ${JSON.stringify(shipsSeen)}`);
    }
    console.log('ships seen', JSON.stringify(shipsSeen));

    // ---- scheduled buses (#66): intercity (ARTESP) & municipal buses at Monday 07:30 BRT,
    // distinct kinds, tap panel opens with "horário programado"/"scheduled" and source credit (never live).
    const buses = () => page.evaluate(() => window.itaverso.busesDebug());
    const bSq0 = new URLSearchParams(lq);
    bSq0.set('view', '56800,15200,8');
    await page.goto(`http://127.0.0.1:${port}/?${bSq0.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => {
      const b = window.itaverso.busesDebug();
      return b && b.intercity > 0 && b.municipal > 0 && (b.list?.length ?? 0) > 0;
    }, null, { timeout: 15_000 }).catch(() => {});
    const bNow = await buses();
    if (!bNow || bNow.intercity < 1 || bNow.municipal < 1) {
      problems.push(`expected active intercity and municipal buses at 07:30 BRT: ${JSON.stringify(bNow)}`);
    } else {
      const target = bNow.all?.find((d) => d.k === 'municipal') ?? bNow.all?.[0];
      if (target) {
        const bSq = new URLSearchParams(lq);
        bSq.set('view', `${Math.round(target.at[0])},${Math.round(target.at[1])},3`);
        await page.goto(`http://127.0.0.1:${port}/?${bSq.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`);
        await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
        await page.waitForFunction(() => (window.itaverso.busesDebug()?.list?.length ?? 0) > 0, null, { timeout: 15_000 })
          .catch(() => {});
        await page.waitForTimeout(1000);
      }
      const bv = page.viewportSize();
      const bVis = await buses();
      const hitBus = bVis?.list?.find((d) => d.at[0] > 20 && d.at[0] < bv.width - 20 && d.at[1] > 20 && d.at[1] < bv.height - 20) ?? bVis?.list?.[0];
      if (!hitBus) {
        problems.push(`no bus drawn in view: ${JSON.stringify(bVis)}`);
      } else {
        await tapAt(hitBus.at[0], hitBus.at[1]);
        await page.waitForFunction(() => document.getElementById('place').open, null, { timeout: 6000 })
          .catch(() => problems.push('a tap on a scheduled bus did not open the panel'));
        const panel = await page.evaluate(() => ({
          t: document.getElementById('place-title').textContent,
          k: document.getElementById('place-kind').textContent,
          f: document.getElementById('place-facts').innerText,
          src: document.getElementById('place-src').innerText,
        }));
        if (!/(horário programado|scheduled)/.test(`${panel.k}\n${panel.f}`) || /dados AIS|AIS data|adsb/i.test(`${panel.k}\n${panel.f}`)) {
          problems.push(`bus panel must show scheduled (never live): ${JSON.stringify(panel)}`);
        }
        if (!/(ARTESP \(CC BY\)|Prefeitura de Itanhaém)/.test(panel.src)) {
          problems.push(`bus panel credit missing: ${JSON.stringify(panel)}`);
        }
        console.log('bus panel', JSON.stringify(panel), 'buses seen', JSON.stringify({ ic: bNow.intercity, mun: bNow.municipal }));
        await page.keyboard.press('Escape');
        await page.screenshot({ path: shot.replace(/(\.png)?$/, '-buses.png') });
      }
    }

    // ---- simulated cars (#64): deterministic road traffic drawn in Centro
    const cq = new URLSearchParams(lq);
    cq.set('view', '57350,15750,3');
    await page.goto(`http://127.0.0.1:${port}/?${cq.toString().replace(/%2C/g, ',').replace(/%3A/g, ':').replace(/%2F/g, '/')}`);
    await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 });
    await page.waitForFunction(() => window.itaverso.marks.viewport_complete, null, { timeout: 30_000 }).catch(() => {});
    await page.waitForFunction(() => (window.itaverso.carsDebug()?.drawn ?? 0) > 0, null, { timeout: 15_000 })
      .catch(() => problems.push('no simulated cars drawn in Centro view'));
    await page.waitForTimeout(1200);
    const carsDbg = await page.evaluate(() => window.itaverso.carsDebug());
    if (!carsDbg || carsDbg.total <= 0 || carsDbg.drawn <= 0) {
      problems.push(`unexpected carsDebug output: ${JSON.stringify(carsDbg)}`);
    }
    console.log('cars seen', JSON.stringify({ total: carsDbg?.total, drawn: carsDbg?.drawn }));
    await page.screenshot({ path: shot.replace(/(\.png)?$/, '-cars.png') });

    // ---- analytics & error reporting (#73): load timings and forced failure in /metrics, zero ?view=/?b= leakage
    const getMetrics = () => new Promise((resolve, reject) => {
      httpGet(`http://127.0.0.1:${livePort}/metrics`, (res) => {
        let text = '';
        res.on('data', (d) => { text += d; });
        res.on('end', () => resolve(text));
      }).on('error', reject);
    });
    const metricsText = await getMetrics();
    for (const mark of ['first_tile', 'viewport_complete']) {
      if (!new RegExp(`itaverso_client_load_seconds_count\\{mark="${mark}",browser="chrome",backend="webgl2",version="0\\.1\\.0"\\} [1-9]`).test(metricsText)) {
        problems.push(`${mark} timing not recorded in /metrics`);
      }
    }
    if (!/itaverso_world_entities\{kind="car"\} [1-9]/.test(metricsText) || !/itaverso_cars_active [1-9]/.test(metricsText)) {
      problems.push('car metrics not active in /metrics');
    }
    if (!reportRequests.length) problems.push('no POST /report timing requests sent during live run');
    for (const req of reportRequests) {
      if (req.url.includes('?') || /(view=|57900|19000|57291|55594|w444654386|\bb=)/.test(req.body)) {
        problems.push(`timing report leaked URL/query params: ${JSON.stringify(req)}`);
      }
    }

    const failPage = await browser.newPage({ viewport: { width: 400, height: 300 }, deviceScaleFactor: 1 });
    const failReports = [];
    failPage.on('request', (r) => {
      if (r.method() === 'POST' && /\/report(\?|$)/.test(r.url())) failReports.push({ url: r.url(), body: r.postData() ?? '' });
    });
    await failPage.addInitScript(() => {
      HTMLCanvasElement.prototype.getContext = () => null;
    });
    await failPage.goto(`http://127.0.0.1:${port}/?backend=webgl2&live=ws://127.0.0.1:${livePort}/ws&view=57900,19000,2&b=w444654386`);
    await failPage.waitForFunction(() => document.documentElement.dataset.phase === 'failed', null, { timeout: 15_000 });
    const failUntil = Date.now() + 5000;
    let errMetrics = '';
    while (Date.now() < failUntil) {
      errMetrics = await getMetrics();
      if (/itaverso_client_errors_total\{kind="backend_init_failure",browser="chrome",backend="webgl2",version="0\.1\.0"\} [1-9]/.test(errMetrics)) break;
      await failPage.waitForTimeout(100);
    }
    if (!/itaverso_client_errors_total\{kind="backend_init_failure",browser="chrome",backend="webgl2",version="0\.1\.0"\} [1-9]/.test(errMetrics)) {
      problems.push(`backend_init_failure not recorded in /metrics: ${errMetrics}`);
    }
    if (!failReports.length) problems.push('backend_init_failure sent no POST /report');
    for (const req of failReports) {
      if (req.url.includes('?') || /(view=|57900|19000|w444654386|\bb=)/.test(req.body)) {
        problems.push(`failure report leaked URL/query params: ${JSON.stringify(req)}`);
      }
    }
    if ((await failPage.context().cookies()).length) problems.push('cookies set during failed load');
    await failPage.close();
    await checkPrivacyStorage();
    console.log('report metrics OK');
  } catch (e) {
    problems.push(`live: ${e.message} ${JSON.stringify(await liveStats().catch(() => null))}`);
  } finally {
    liveRestarting = true;
    await page.goto('about:blank').catch(() => {});
    await stopServer(srv);
    liveRestarting = false;
  }
}

const cookies = await page.context().cookies();
if (cookies.length) problems.push(`unexpected cookies: ${JSON.stringify(cookies)}`);

await browser.close();
server.close();

for (const n of notFound) problems.push(`http ${n}`);
if (problems.length) {
  console.error('FAILED:\n' + problems.join('\n'));
  process.exit(1);
}
console.log('OK');
