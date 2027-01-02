// Itaverso viewer shell (#129).
//
// * Picks the WebGPU build when `navigator.gpu` gives us an adapter, otherwise the WebGL2
//   build; `?backend=webgpu|webgl2` forces one.
// * Splash with a thin progress line until the first tiles are on screen, then fades to the
//   map; a friendly message if neither backend can start.
// * The chrome (zoom / home buttons, keys, About sheet) is HTML. It drives the camera through
//   the wasm's exported `zoom_by`, `pan_by` and `go_home`; the wasm reports the view back
//   with `itaverso.view()`.
// * Map tiles (#135): the wasm asks for tiles with `itaverso.tileWant()`; `tiles.js`, in a
//   worker when it can, fetches them with a small priority queue and lets the browser
//   decode the WebP; the wasm takes the RGBA pixels with `tileTake()` / `tilePixels()`.
// * The view is kept in the address bar as `?view=x,y,scale` (#41, `viewurl.js`), updated with
//   history.replaceState shortly after the map stops moving; "Compartilhar esta vista" in the
//   About sheet shares or copies that link.
// * A single tap on a building (#42, `places.js`) highlights it and opens the place panel; the
//   wasm reports the tap with `itaverso.tap()` once the double-tap window has passed. While it
//   is open the address bar carries `?b=<osm id>`, and a link with `?b=` opens it on load.
// * Search (#43, `search.js`): the magnifier above the zoom buttons, or `/`, opens a search
//   sheet over the places data; picking a result opens its place panel or moves the map to it.
//   `?list=<ids>` opens the sheet on a list of places someone shared.
// * Live layers (#155, `live.js`): only when the page names a server, with `?live=ws://…` or
//   `<meta name="itaverso-live">`, a WebSocket to itaverso-server whose binary frames the wasm
//   takes with `itaverso.liveTake()`. Without one, live.js is not even loaded.
// * `?debug=1` adds the stats HUD and the benchmark links (the wasm calls
//   `itaverso.stats(json)` twice a second and `itaverso.event(name, json)`).

import { formatView, getParam, withParam } from './viewurl.js';
import { initPlaces, validId } from './places.js';
import { initSearch, parseList } from './search.js';
import { coarseBrowser, createReporter, reportUrl, resolveLiveUrl } from './report.js';
import { detectBrowserTier, hasWebGL2Support } from './tier.js';

const q = new URLSearchParams(location.search);
const forced = q.get('backend');
const deviceTier = detectBrowserTier();
const debug = q.getAll('debug').flatMap((v) => v.split(',')).includes('1');
const root = document.documentElement;
const $ = (id) => document.getElementById(id);
const hud = $('hud');
const bar = $('bar');
const resultEl = $('result');
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const LIVE_META = document.querySelector('meta[name="itaverso-live"]')?.content;
const reporter = createReporter({
  url: reportUrl(location.search, LIVE_META),
  browser: coarseBrowser(navigator.userAgent),
});

const state = {
  backend: null,
  reason: '',
  marks: { loader: Math.round(performance.now()) },
  stats: null,
  sizes: null,
  wasm: null,
  mod: null,
  errors: [],
  contextLost: 0,
  bench: null,
  view: null,
  limits: -1,
};
const MAX_ERRORS = 32;
function pushError(msg) {
  state.errors.push(String(msg));
  if (state.errors.length > MAX_ERRORS) {
    state.errors.splice(0, state.errors.length - MAX_ERRORS);
  }
}

// ---------------------------------------------------------------- language
// PT-BR is the main language and EN the second (#44). The choice comes from ?lang=pt|en, then the
// visitor's saved choice, else PT-BR. The switch in the About sheet saves it and reloads.
const EN = {
  map: 'Illustrated map of Itanhaém',
  zoom: 'Zoom',
  in: 'Zoom in',
  out: 'Zoom out',
  home: 'Back to Centro',
  about: 'About Itaverso and credits',
  close: 'Close',
  lede: 'An illustrated map of Itanhaém, drawn cell by cell. Still a work in progress.',
  see: 'See progress →',
  'see-short': 'See progress',
  ofcity: 'of the planned map drawn',
  'how-h': 'How it is made',
  how: 'Each cell covers 224 m of ground. It starts from a 3D view of the city, which an image model redraws as an illustration; the cells are then stitched to their neighbours and cut into zoom levels, like any web map.',
  'credits-h': 'Credits',
  'c-author': 'Made by',
  'lang-group': 'Language',
  'c-base': '3D base',
  'c-art': 'Illustration',
  'c-map': 'Map',
  'c-osm': '© OpenStreetMap contributors',
  'c-planes': 'Aircraft',
  'c-ships': 'Ships',
  'c-weather': 'Weather',
  'c-clouds': 'Clouds',
  'sat-time': (hm) => `Satellite image ${hm}`,
  'c-tide': 'Tide & waves',
  'c-copernicus': 'generated using',
  'tide-note': 'Tide: Open-Meteo model, not for navigation',
  'tide-now': (state, level) => (state ? `${state} · ${level} m` : `Now ${level} m`),
  'tide-rising': 'Rising',
  'tide-falling': 'Falling',
  'support-h': 'Support Itaverso',
  support: 'Every drawing on the map costs an AI call. If you would like to help draw more of Itanhaém:',
  'new-tab': '(opens in a new tab)',
  'pix-kind': 'random key (Brazil)',
  'pix-copy': 'Copy Pix key',
  'pix-copied': 'Pix key copied',
  'pix-fail': 'Select the key to copy it',
  'insp-h': 'Inspiration',
  and: 'and',
  hint: 'Drag to move. Zoom with the mouse wheel, a double-click or the <kbd>+</kbd> <kbd>−</kbd> keys; <kbd>0</kbd> goes back to Centro and <kbd>/</kbd> opens search.',
  'hint-touch': 'Drag to move. Double-tap, or pinch with two fingers, to zoom.',
  share: 'Share this view',
  'share-text': 'Itanhaém on Itaverso, an illustrated map',
  copied: 'Link copied',
  'copy-fail': 'Copy the link from the address bar',
  compass: 'Compass',
  'compass-n': (d) => `Compass: north points ${d}° to the right of the top of the screen`,
  loading: 'Opening the map…',
  'fail-h': 'The map could not open in this browser.',
  fail: 'It needs WebGPU or WebGL2. Try reloading the page, or open it in an up-to-date browser.',
  retry: 'Try again',
  undrawn: 'being drawn',
  'place-share': 'Share',
  search: 'Search the map',
  'search-input': 'Search places, streets and neighbourhoods',
  'search-ph': 'Places, streets, neighbourhoods',
  results: 'Results',
  'list-text': 'Places in Itanhaém on Itaverso',
  privacy: 'Anonymous stats, no cookies',
  'media-mode': 'Image mode',
  'panel-1': 'Parish Church',
  'panel-2': 'Boca da Barra',
  'panel-3': 'Praia dos Sonhos',
};
const LANG_KEY = 'itaverso.lang';
const langParam = new URLSearchParams(location.search).get('lang');
let savedLang = null;
try { savedLang = localStorage.getItem(LANG_KEY); } catch { /* storage blocked: use the default */ }
const en = (langParam || savedLang || 'pt').toLowerCase().startsWith('en');
if (langParam) { try { localStorage.setItem(LANG_KEY, en ? 'en' : 'pt'); } catch { /* ignore */ } }
function switchLang(to) {
  try { localStorage.setItem(LANG_KEY, to); } catch { /* ignore */ }
  // Edit the raw query string: URLSearchParams would re-encode the commas in `view` (%2C).
  const parts = location.search.slice(1).split('&').filter((p) => p && !p.startsWith('lang='));
  if (to !== 'pt') parts.push(`lang=${to}`);
  location.replace(location.pathname + (parts.length ? `?${parts.join('&')}` : '') + location.hash);
}
for (const a of document.querySelectorAll('[data-lang]')) {
  const on = (a.dataset.lang === 'en') === en;
  if (on) a.setAttribute('aria-current', 'true'); else a.removeAttribute('aria-current');
  a.addEventListener('click', (e) => { e.preventDefault(); if (!on) switchLang(a.dataset.lang); });
}
const t = (key, pt) => (en ? EN[key] : pt);
const compassLabel = (d) => (en ? EN['compass-n'](d) : `Bússola: o norte aponta ${d}° à direita do topo da tela`);
if (en) {
  root.lang = 'en-US';
  document.title = 'Itaverso · An illustrated map of Itanhaém';
  document.querySelector('meta[name=description]')?.setAttribute('content', 'Itaverso is an illustrated, living map of Itanhaém, Brazil, drawn cell by cell: from the old town to Praia dos Sonhos. A project by Jonathan Peris.');
  for (const el of document.querySelectorAll('[data-i18n]')) el.textContent = EN[el.dataset.i18n];
  for (const el of document.querySelectorAll('[data-i18n-html]')) el.innerHTML = EN[el.dataset.i18nHtml];
  for (const el of document.querySelectorAll('[data-i18n-ph]')) el.placeholder = EN[el.dataset.i18nPh];
  for (const el of document.querySelectorAll('[data-i18n-aria]')) {
    el.setAttribute('aria-label', EN[el.dataset.i18nAria]);
    if (el.title) el.title = `${EN[el.dataset.i18nAria]} ${el.title.replace(/^[^(]*/, '')}`;
  }
}

// ---------------------------------------------------------------- splash
let shown = 0.04;
function progress(p) {
  shown = Math.max(shown, Math.min(p, 1));
  $('splash-line').style.transform = `scaleX(${shown})`;
}
function setPhase(p) {
  if (root.dataset.phase === 'failed' && p !== 'failed') return;
  root.dataset.phase = p;
}
let revealTimer = 0;

// ---------------------------------------------------------------- credit line
// Shown when the map appears, then collapsed to the ⓘ button after 5 s or at the first interaction.
let creditTimer = 0;
const COLLAPSE_EVENTS = ['pointerdown', 'wheel', 'keydown'];
function collapseCredit() {
  clearTimeout(creditTimer);
  creditTimer = 0;
  for (const ev of COLLAPSE_EVENTS) window.removeEventListener(ev, onFirstInteraction);
  const box = document.querySelector('.credit');
  if (!box || box.classList.contains('min')) return;
  box.classList.add('min');
  $('credit-line')?.setAttribute('inert', '');
}
function onFirstInteraction(e) {
  // Interacting with the credit line itself (e.g. following the © OpenStreetMap link) must not hide it.
  if (e.target instanceof Element && e.target.closest('.credit')) return;
  collapseCredit();
}
function scheduleCreditCollapse() {
  creditTimer = setTimeout(collapseCredit, 5000);
  for (const ev of COLLAPSE_EVENTS) window.addEventListener(ev, onFirstInteraction, { passive: true });
}
// `?b=` on load: open that place once the map is up; without `?view=`, centre the map on it
let pendingPlace = validId(getParam(location.search, 'b')) ? getParam(location.search, 'b') : null;
function openPendingPlace() {
  const id = pendingPlace;
  pendingPlace = null;
  places.open(id, { center: getParam(location.search, 'view') == null })
    .then((ok) => { if (ok === false) writePlaceUrl(null); })
    .catch((e) => pushError(`places: ${e}`));
}
function reveal() {
  if (root.dataset.phase !== 'loading') return;
  progress(1);
  setTimeout(() => {
    setPhase('map');
    if (pendingPlace && state.view) openPendingPlace();
    else if (sharedList.length) search.showList();
    $('splash').removeAttribute('role');
    scheduleCreditCollapse();
  }, reduceMotion.matches ? 0 : 250);
}
function fail(why) {
  pushError(why);
  if (root.dataset.phase === 'map') return;
  reporter.error('backend_init_failure', state.backend || 'none');
  setPhase('failed');
  render();
}
$('retry').onclick = () => location.reload();

// ---------------------------------------------------------------- debug HUD
const ms = (v) => (v == null ? '–' : `${Math.round(v)} ms`);
const mb = (b) => (b == null ? '–' : `${(b / 1048576).toFixed(1)} MB`);
const fmtPct = (p) => (p ? `p50 ${p.p50.toFixed(0)} / p5 ${p.p5.toFixed(0)}` : '–');

function linkFor(changes) {
  const p = new URLSearchParams(location.search);
  for (const [k, v] of Object.entries(changes)) {
    if (v == null) p.delete(k); else p.set(k, v);
  }
  const s = p.toString();
  return location.pathname + (s ? `?${s}` : '');
}

function buildBar() {
  const n = q.get('n') || '0';
  const items = [
    ['progress', null, false],
    ['auto', { backend: null }, !forced],
    ['WebGPU', { backend: 'webgpu' }, forced === 'webgpu'],
    ['WebGL2', { backend: 'webgl2' }, forced === 'webgl2'],
    ['no sprites', { n: null }, n === '0'],
    ['1k', { n: '1000' }, n === '1000'],
    ['5k', { n: '5000' }, n === '5000'],
    ['10k', { n: '10000' }, n === '10000'],
    ['bench 30 s', { bench: '30' }, q.get('bench') === '30'],
    ['soak 10 min', { bench: '600' }, q.get('bench') === '600'],
    ['interactive', { bench: null }, !q.get('bench')],
  ];
  for (const [label, ch, on] of items) {
    const a = document.createElement('a');
    a.textContent = label;
    a.href = ch ? linkFor(ch) : './progress/';
    if (on) a.className = 'on';
    bar.appendChild(a);
  }
  const copy = document.createElement('button');
  copy.textContent = 'copy stats';
  copy.onclick = () => copyText(JSON.stringify(report(), null, 1));
  bar.appendChild(copy);
  const hide = document.createElement('button');
  hide.textContent = 'hide';
  hide.onclick = () => root.classList.toggle('hidden');
  bar.appendChild(hide);
}

function copyText(text) {
  (navigator.clipboard?.writeText(text) ?? Promise.reject()).catch(() => {
    const ta = document.createElement('textarea');
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  });
}

function wasmHeap() {
  try { return state.wasm?.memory?.buffer?.byteLength; } catch { return undefined; }
}

function report() {
  return {
    url: location.href,
    ua: navigator.userAgent,
    backend: state.backend,
    backend_reason: state.reason,
    screen: [screen.width, screen.height, devicePixelRatio],
    marks_ms: state.marks,
    bundle: state.sizes?.[state.backend] ?? null,
    wasm_heap_bytes: wasmHeap(),
    js_heap_bytes: performance.memory?.usedJSHeapSize,
    context_lost: state.contextLost,
    errors: state.errors.slice(-5),
    stats: state.stats,
    bench: state.bench,
    view: state.view,
  };
}

function render() {
  if (!debug) return;
  const s = state.stats;
  const m = state.marks;
  const size = state.sizes?.[state.backend];
  const lines = [];
  lines.push(`<b>Itaverso</b> · <b>${state.backend ?? '?'}</b>${s?.adapter ? ` · ${escapeHtml(s.adapter)}` : ''}`);
  if (s) {
    lines.push(`fps <b>${s.fps.toFixed(0)}</b> · 10 s ${fmtPct(s.all)} · panning ${fmtPct(s.moving)}`);
    lines.push(`sprites <b>${s.n}</b> · occlusion ${s.occlusion ? 'on' : 'off'} · level z${s.z}`);
    const tl = s.tiles;
    lines.push(`tiles ${tl.loaded}/${tl.wanted} · shown ${tl.visible} · cache ${tl.cache} · req ${tl.requested} · evict ${tl.evicted}`);
    lines.push(`canvas ${s.canvas[0]}×${s.canvas[1]} @${s.dpr}x · tier ${escapeHtml(s.tier ?? deviceTier)} · depth ${s.depth[0]}×${s.depth[1]}`);
  }
  const lv = s?.live;
  if (live && lv) lines.push(`live ${lv.conn ? `conn ${lv.conn}` : 'offline'} · ${lv.entities} entities (${lv.moving} moving)${lv.weather ? ` · weather ${lv.temp_c ?? '–'} °C` : ''} · seq ${lv.seq ?? '–'} · snap ${lv.snapshots} · gaps ${lv.gaps}`);
  if (state.view) lines.push(`view ${state.view.map((v) => +v.toFixed(2)).join(',')}`);
  lines.push(`bundle ${size ? `${mb(size.br)} br / ${mb(size.gz)} gz (wasm+js)` : '–'}`);
  const jsHeap = performance.memory?.usedJSHeapSize;
  lines.push(`mem wasm ${mb(wasmHeap())}${jsHeap ? ` · js ${mb(jsHeap)}` : ''}`);
  lines.push(`first frame ${ms(m.first_frame)} · first tile ${ms(m.first_tile)} · viewport ${ms(m.viewport_complete)}`);
  if (s) {
    const up = s.uptime;
    lines.push(`uptime ${Math.floor(up / 60)}m${String(Math.floor(up % 60)).padStart(2, '0')}s${s.bench != null ? ` · bench ${typeof s.bench === 'number' ? `${s.bench.toFixed(0)} s` : s.bench}` : ''}`);
  }
  if (state.contextLost) lines.push(`<span class="bad">context lost ×${state.contextLost}</span>`);
  if (state.errors.length) lines.push(`<span class="bad">errors ${state.errors.length}: ${escapeHtml(state.errors.at(-1)).slice(0, 160)}</span>`);
  hud.innerHTML = lines.join('\n');
}

function escapeHtml(s) {
  return String(s).replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
}

function showBench(b) {
  state.bench = b;
  const size = state.sizes?.[state.backend];
  const row = [
    navigator.userAgent.replace(/\|/g, '/'),
    state.backend,
    b.n,
    b.all?.p50?.toFixed(1), b.all?.p5?.toFixed(1),
    b.last60?.p50?.toFixed(1), b.last60?.p5?.toFixed(1),
    b.jank50ms, b.worst_ms,
    Math.round(state.marks.first_tile ?? -1),
    mb(wasmHeap()),
    size ? mb(size.br) : '',
    state.contextLost,
  ].join(' | ');
  resultEl.style.display = 'block';
  resultEl.textContent =
    `Bench done (${b.secs} s, ${b.n} sprites, ${state.backend})\n` +
    `all frames: p50 ${b.all?.p50} fps, p5 ${b.all?.p5} fps\n` +
    `last 60 s:  p50 ${b.last60?.p50} fps, p5 ${b.last60?.p5} fps\n` +
    `frames > 50 ms: ${b.jank50ms}, worst ${b.worst_ms} ms\n\n` +
    `Row for docs/research/viewer-poc.md (UA | backend | n | p50 | p5 | p50 last60 | p5 last60 | jank | worst ms | TTFT ms | wasm heap | bundle br | ctx lost):\n| ${row} |\n`;
  const btn = document.createElement('button');
  btn.textContent = 'copy result';
  btn.onclick = () => copyText(`| ${row} |\n\n${JSON.stringify(report())}`);
  const close = document.createElement('button');
  close.textContent = 'close';
  close.style.marginLeft = '8px';
  close.onclick = () => { resultEl.style.display = 'none'; };
  resultEl.append(btn, close);
}

// ---------------------------------------------------------------- "em desenho" note
// Rendered here with the system font at the device pixel ratio and handed to the wasm as
// RGBA pixels (only alpha is used), so the wasm carries no font.
function makeLabel() {
  const qDpr = Number.parseFloat(q.get('dpr') ?? '');
  const rawDpr = Number.isFinite(qDpr) && qDpr > 0.1 && qDpr <= 4
    ? qDpr
    : (deviceTier === 'low' ? Math.min(window.devicePixelRatio || 1, 2) : (window.devicePixelRatio || 1));
  const dpr = Math.min(Math.max(rawDpr, 1), 4);
  const text = t('undrawn', 'em desenho');
  const c = document.createElement('canvas');
  const g = c.getContext('2d');
  if (!g) return null;
  const font = `italic ${Math.round(13.5 * dpr)}px "Iowan Old Style", "Palatino Linotype", Palatino, Georgia, serif`;
  g.font = font;
  const tw = Math.ceil(g.measureText(text).width);
  const rule = Math.round(18 * dpr);
  const gap = Math.round(8 * dpr);
  const w = tw + 2 * (rule + gap) + 4;
  const h = Math.round(24 * dpr);
  c.width = w;
  c.height = h;
  g.font = font;
  g.fillStyle = '#000';
  g.textAlign = 'center';
  g.textBaseline = 'middle';
  g.fillText(text, w / 2, h / 2);
  // short rules either side, like a note on a drawing board
  const y = Math.round(h / 2) + 0.5;
  g.globalAlpha = 0.55;
  g.fillRect(2, y - dpr / 2, rule, Math.max(1, Math.round(dpr * 0.75)));
  g.fillRect(w - 2 - rule, y - dpr / 2, rule, Math.max(1, Math.round(dpr * 0.75)));
  return { w, h, px: new Uint8Array(g.getImageData(0, 0, w, h).data.buffer) };
}
let label = null;
try { label = makeLabel(); } catch { label = null; }

// ---------------------------------------------------------------- map tiles (#135)
const TILE_CONCURRENCY = 6;
const MAX_READY = 12;
const EMPTY_U32 = new Uint32Array(0);
const EMPTY_U8 = new Uint8Array(0);
const KEY_X_MUL = 0x100000; // 2^20
const KEY_Z_MUL = 0x10000000000; // 2^40
const packTileKey = (z, x, y) => z * KEY_Z_MUL + x * KEY_X_MUL + y;

function createReadyQueue() {
  let buf = [];
  let head = 0;
  return {
    get size() { return buf.length - head; },
    push(t) { buf.push(t); },
    shift() {
      if (head >= buf.length) return null;
      const item = buf[head];
      buf[head] = undefined;
      head++;
      if (head >= buf.length) {
        buf.length = 0;
        head = 0;
      } else if (head >= 16 && head * 2 >= buf.length) {
        buf = buf.slice(head);
        head = 0;
      }
      return item;
    },
    rankAndPrune(wantedRank) {
      if (head >= buf.length) return 0;
      const keep = [];
      let dropped = 0;
      for (let i = head; i < buf.length; i++) {
        const t = buf[i];
        if (wantedRank.has(packTileKey(t.z, t.x, t.y))) keep.push(t);
        else dropped++;
      }
      keep.sort((a, b) => wantedRank.get(packTileKey(a.z, a.x, a.y)) - wantedRank.get(packTileKey(b.z, b.x, b.y)));
      buf = keep;
      head = 0;
      return dropped;
    },
  };
}

function updateWantedRank(wantedRank, keys) {
  wantedRank.clear();
  for (let i = 0; i + 2 < keys.length; i += 3) {
    wantedRank.set(packTileKey(keys[i], keys[i + 1], keys[i + 2]), i);
  }
}

const readyTiles = createReadyQueue(); // decoded colour tiles waiting for wasm upload
const tileWantedRank = new Map();
const readyDepthTiles = createReadyQueue(); // decoded depth tiles (#68) waiting for wasm upload
const depthWantedRank = new Map();
let takenTile = null;
let takenDepthTile = null;
let tileLoader = null;
let depthLoader = null;
let pendingWant = null;
let pendingManifest = null;
let pendingDepthWant = null;
let pendingDepthManifest = null;
// Tile host (#29): the deploy adds <meta name="itaverso-tiles" content="https://tiles..."> so the
// map reads its tiles from the CDN; builds without it (local, pull requests) use ./assets/tiles/.
// `?tiles=local` forces the local copy.
const TILE_HOST = q.get('tiles') === 'local'
  ? '' : (document.querySelector('meta[name="itaverso-tiles"]')?.content || '').replace(/\/+$/, '');
function startTileChannel({ base, pathPrefix, concurrency, premultiply = false, ready, wantedRank, onError }) {
  const host = TILE_HOST;
  let delegate = null;
  let lastManifest = null;
  let lastWant = null;
  let fallingBack = false;

  const handleTile = (t) => {
    if (!wantedRank.has(packTileKey(t.z, t.x, t.y))) {
      delegate?.ack(1);
      return;
    }
    ready.push(t);
  };

  const onMain = () => import('./tiles.js').then(({ createTileLoader }) => {
    const loader = createTileLoader({
      base,
      host,
      pathPrefix,
      concurrency,
      maxReady: MAX_READY,
      initialUnconsumed: ready.size,
      premultiply,
      onTile: handleTile,
      onError,
    });
    return {
      want: (keys) => loader.want(keys),
      setManifest: (text) => { if (host) loader.setManifest(text); },
      ack: (n) => loader.ack(n),
    };
  });

  const facade = {
    want(keys) {
      lastWant = keys;
      delegate?.want(keys);
    },
    setManifest(text) {
      lastManifest = text;
      delegate?.setManifest(text);
    },
    ack(n) {
      if (n > 0) delegate?.ack(n);
    },
  };

  function swapToMain(brokenWorker) {
    if (fallingBack) return;
    fallingBack = true;
    if (brokenWorker) {
      brokenWorker.onmessage = null;
      brokenWorker.onerror = null;
      try { brokenWorker.terminate(); } catch { /* ignore */ }
    }
    delegate = null;
    onMain().then((mainDelegate) => {
      delegate = mainDelegate;
      if (lastManifest) mainDelegate.setManifest(lastManifest);
      if (lastWant) mainDelegate.want(lastWant);
    }).catch((e) => pushError(`${pathPrefix} fallback: ${e}`));
  }

  return new Promise((resolve, reject) => {
    let w;
    try { w = new Worker('./tile-worker.js', { type: 'module' }); } catch {
      onMain().then((d) => { delegate = d; resolve(facade); }, reject);
      return;
    }
    let settled = false;
    const giveUp = () => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      w.onmessage = null;
      w.onerror = null;
      try { w.terminate(); } catch { /* ignore */ }
      onMain().then((d) => { delegate = d; resolve(facade); }, reject);
    };
    const timer = setTimeout(giveUp, 4000);
    w.onerror = giveUp;
    w.onmessage = (e) => {
      const m = e.data;
      if (m.type === 'tile') {
        handleTile(m);
      } else if (m.type === 'tile_error') {
        onError?.();
      } else if (m.type === 'ready') {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        delegate = {
          want: (keys) => w.postMessage({ type: 'want', keys }),
          setManifest: (text) => { if (host) w.postMessage({ type: 'manifest', text }); },
          ack: (n) => { if (n > 0) w.postMessage({ type: 'ack', n }); },
        };
        w.onerror = (err) => {
          pushError(`${pathPrefix} worker crashed: ${err?.message || 'error'}`);
          swapToMain(w);
        };
        resolve(facade);
      } else if (m.type === 'unsupported') {
        giveUp();
      }
    };
    w.postMessage({ type: 'init', base, host, pathPrefix, concurrency, maxReady: MAX_READY, premultiply });
  });
}

function makeLayerChannel({ subPath, pathPrefix, concurrency = 4, premultiply = false }) {
  const ch = {
    manifestText: '',
    ready: createReadyQueue(),
    wantedRank: new Map(),
    taken: null,
    loader: null,
    pendingWant: null,
    started: false,
    enabled: false,
    setManifest(text) {
      ch.manifestText = text || '';
      ch.enabled = Boolean(ch.manifestText);
      if (ch.loader && ch.manifestText) ch.loader.setManifest(ch.manifestText);
    },
    ensureStarted() {
      if (ch.started || !ch.enabled) return;
      ch.started = true;
      startTileChannel({
        base: new URL(`./assets/tiles/${subPath}/`, location.href).href,
        pathPrefix,
        concurrency,
        premultiply,
        ready: ch.ready,
        wantedRank: ch.wantedRank,
      }).then((l) => {
        ch.loader = l;
        if (ch.manifestText) l.setManifest(ch.manifestText);
        if (ch.pendingWant) l.want(ch.pendingWant);
        ch.pendingWant = null;
      }).catch((e) => pushError(`${pathPrefix} loader: ${e}`));
    },
    want(keys) {
      const k = Array.from(keys);
      updateWantedRank(ch.wantedRank, k);
      const dropped = ch.ready.rankAndPrune(ch.wantedRank);
      if (dropped > 0 && ch.loader) ch.loader.ack(dropped);
      if (!ch.enabled) return;
      if (ch.loader) ch.loader.want(k);
      else {
        ch.pendingWant = k;
        if (k.length) ch.ensureStarted();
      }
    },
    take() {
      ch.taken = ch.ready.shift();
      const t = ch.taken;
      if (!t) return EMPTY_U32;
      ch.loader?.ack(1);
      return new Uint32Array([t.z, t.x, t.y, t.w, t.h]);
    },
    pixels() {
      const px = ch.taken ? new Uint8Array(ch.taken.buffer) : EMPTY_U8;
      ch.taken = null;
      return px;
    },
  };
  return ch;
}
const auxChannel = makeLayerChannel({ subPath: 'aux', pathPrefix: 'x', concurrency: 4, premultiply: false });
const nightChannel = makeLayerChannel({ subPath: 'e', pathPrefix: 'e', concurrency: 4, premultiply: false });
const fgChannel = makeLayerChannel({ subPath: 'fg', pathPrefix: 'fg', concurrency: 4, premultiply: true });
startTileChannel({
  base: new URL('./assets/tiles/', location.href).href,
  pathPrefix: 't',
  concurrency: TILE_CONCURRENCY,
  ready: readyTiles,
  wantedRank: tileWantedRank,
  onError: () => reporter.error('tile_fetch_failure', state.backend),
}).then((l) => {
  tileLoader = l;
  // the manifest first: with a tile host, URLs need its hashes
  if (pendingManifest) l.setManifest(pendingManifest);
  pendingManifest = null;
  if (pendingWant) l.want(pendingWant);
  pendingWant = null;
}).catch((e) => fail(`tile loader: ${e}`));

// ---------------------------------------------------------------- live layers (#155)
// `?live=` (local runs) or the deploy's <meta name="itaverso-live">. Neither: nothing happens.
let live = null;
const LIVE_URL = resolveLiveUrl(location.search, LIVE_META)?.href ?? null;
if (LIVE_URL) {
  import('./live.js').then(({ createLiveSocket }) => {
    live = createLiveSocket({ url: LIVE_URL });
  }).catch((e) => pushError(`live: ${e}`));
}

// ---------------------------------------------------------------- URL state (#41)
// `?view=x,y,scale` follows the map ~400 ms after it stops moving, with replaceState (no history
// entries). Only after the visitor moves it: a plain load keeps its URL as it was, and a load
// with `?view=` keeps exactly what was given until then. Other params (`lang`, ...) are kept.
const VIEW_DEBOUNCE_MS = 400;
let userMoved = false;
let viewTimer = 0;
let lastViewAt = 0;
function writeViewUrl() {
  clearTimeout(viewTimer);
  viewTimer = 0;
  if (!state.view || q.get('bench')) return;
  const v = formatView(...state.view);
  if (getParam(location.search, 'view') === v) return;
  try {
    history.replaceState(history.state, '', location.pathname + withParam(location.search, 'view', v) + location.hash);
  } catch { /* some embedded browsers limit replaceState: the URL just stays as it was */ }
}
function scheduleViewUrl() {
  lastViewAt = performance.now();
  if (viewTimer) return;
  const check = () => {
    const left = VIEW_DEBOUNCE_MS - (performance.now() - lastViewAt);
    if (left > 4) {
      viewTimer = setTimeout(check, left);
    } else {
      viewTimer = 0;
      writeViewUrl();
    }
  };
  viewTimer = setTimeout(check, VIEW_DEBOUNCE_MS);
}
const markMoved = () => { userMoved = true; };
// `?b=<osm id>` while the place panel is open (#42): set or cleared at once, also with replaceState
// (and `?list=`, #43): one param, set or cleared at once
function writeParam(key, value) {
  const s = withParam(location.search, key, value);
  if (s === location.search) return;
  try { history.replaceState(history.state, '', location.pathname + s + location.hash); } catch { /* see writeViewUrl */ }
}
const writePlaceUrl = (id) => writeParam('b', id);

// ---------------------------------------------------------------- places (#42)
// z 8 tiles that exist: a tap on undrawn paper selects nothing
let drawn = null;
let drawnFor = null;
function parseDrawn(text) {
  const set = new Set();
  const len = text.length;
  let pos = 0;
  while (pos < len) {
    let nl = text.indexOf('\n', pos);
    if (nl === -1) nl = len;
    let i = pos;
    pos = nl + 1;
    while (i < nl && text.charCodeAt(i) <= 32) i++;
    if (i >= nl || text.charCodeAt(i) !== 56 /* '8' */) continue;
    i++;
    if (i >= nl || text.charCodeAt(i) > 32) continue;
    while (i < nl && text.charCodeAt(i) <= 32) i++;
    const x0 = i;
    while (i < nl && text.charCodeAt(i) > 32) i++;
    if (i === x0) continue;
    const tx = Number(text.slice(x0, i));
    while (i < nl && text.charCodeAt(i) <= 32) i++;
    const y0 = i;
    while (i < nl && text.charCodeAt(i) > 32) i++;
    if (i === y0) continue;
    const ty = Number(text.slice(y0, i));
    if (Number.isInteger(tx) && Number.isInteger(ty) && tx >= 0 && ty >= 0 && tx < 65536 && ty < 65536) {
      set.add((tx << 16) | ty);
    }
  }
  return set;
}
function isDrawn(x, y) {
  const text = window.itaverso.manifestText;
  if (drawnFor !== text) {
    drawnFor = text;
    drawn = parseDrawn(text);
  }
  const tx = Math.floor(x / 512);
  const ty = Math.floor(y / 512);
  return tx >= 0 && ty >= 0 && tx < 65536 && ty < 65536 && drawn.has((tx << 16) | ty);
}
const places = initPlaces({
  base: new URL('./assets/places/', location.href).href,
  en,
  isDrawn,
  panel: $('place'),
  wrap: $('wrap'),
  goTo: (x, y, scale) => cmd('go_to', x, y, scale),
  onSelect: writePlaceUrl,
  share: () => shareView(),
  focusMap: () => canvas.focus({ preventScroll: true }),
});

// ---------------------------------------------------------------- weather (#60)
// "Imagem de satélite das HH:MM" under the clouds credit, in Itanhaém time, while a cloud
// mask is drawn. Nothing about the weather is written on the map itself.
const satFmt = new Intl.DateTimeFormat(en ? 'en-GB' : 'pt-BR', { timeZone: 'America/Sao_Paulo', hour: '2-digit', minute: '2-digit', hour12: false });
function setSatTime(ms) {
  const el = $('sat-time');
  if (!el) return;
  if (!(ms > 0)) { el.hidden = true; el.textContent = ''; return; }
  const hm = satFmt.format(new Date(ms));
  el.textContent = en ? EN['sat-time'](hm) : `Imagem de satélite das ${hm}`;
  el.hidden = false;
}

// ---------------------------------------------------------------- tide (#61)
// Under the tide credit: rising or falling (from the trend between two different reports) and the
// modelled level, e.g. "Enchendo · −0,11 m", while the tide edge is drawn. The note that it is a
// model and not for navigation is always there.
const levelFmt = new Intl.NumberFormat(en ? 'en-GB' : 'pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: 2, signDisplay: 'exceptZero' });
function setTide(json) {
  const el = $('tide-now');
  if (!el) return;
  let v = null;
  try { v = JSON.parse(json); } catch (e) { pushError(`tide: ${e}`); }
  if (!v || typeof v.level !== 'number' || !Number.isFinite(v.level)) { el.hidden = true; el.textContent = ''; return; }
  const level = levelFmt.format(v.level).replace('-', '−');
  const trend = v.trend > 0 ? t('tide-rising', 'Enchendo') : v.trend < 0 ? t('tide-falling', 'Vazando') : '';
  el.textContent = en ? EN['tide-now'](trend, level) : (trend ? `${trend} · ${level} m` : `Agora ${level} m`);
  el.hidden = false;
}

// ---------------------------------------------------------------- wasm bridge
let first = { tile: false, complete: false };
const setReducedMotion = () => state.mod?.set_reduced_motion?.(reduceMotion.matches);
reduceMotion.addEventListener?.('change', setReducedMotion);
const zoomInBtn = $('zoom-in');
const zoomOutBtn = $('zoom-out');
const pinEl = $('pin');
let vpW = window.innerWidth;
let vpH = window.innerHeight;
window.addEventListener('resize', () => {
  vpW = window.innerWidth;
  vpH = window.innerHeight;
  placePin();
}, { passive: true });
window.itaverso = {
  // pyramid tile list (tiles/manifest.txt from crates/tiler), read once by the wasm at start
  manifestText: '',
  manifest() { return window.itaverso.manifestText; },
  labelSize() { return new Uint32Array(label ? [label.w, label.h] : [0, 0]); },
  labelPixels() { return label ? label.px : EMPTY_U8; },
  // flat [z, x, y, ...], most urgent first; a view into wasm memory, so copy it
  tileWant(keys) {
    const k = Array.from(keys);
    // decoded tiles that left the list are dropped, the rest are uploaded in priority order,
    // so the per-frame upload budget goes to the current view first
    updateWantedRank(tileWantedRank, k);
    const dropped = readyTiles.rankAndPrune(tileWantedRank);
    if (dropped > 0 && tileLoader) tileLoader.ack(dropped);
    if (tileLoader) tileLoader.want(k); else pendingWant = k;
  },
  tileTake() {
    takenTile = readyTiles.shift();
    const t = takenTile;
    if (!t) return EMPTY_U32;
    tileLoader?.ack(1);
    return new Uint32Array([t.z, t.x, t.y, t.w, t.h]);
  },
  tilePixels() {
    const px = takenTile ? new Uint8Array(takenTile.buffer) : EMPTY_U8;
    takenTile = null;
    return px;
  },
  // depth pyramid (#68): empty when the map build has no depth/manifest.txt
  depthManifestText: '',
  depthManifest() { return window.itaverso.depthManifestText; },
  depthWant(keys) {
    const k = Array.from(keys);
    updateWantedRank(depthWantedRank, k);
    const dropped = readyDepthTiles.rankAndPrune(depthWantedRank);
    if (dropped > 0 && depthLoader) depthLoader.ack(dropped);
    if (depthLoader) depthLoader.want(k); else pendingDepthWant = k;
  },
  depthTake() {
    takenDepthTile = readyDepthTiles.shift();
    const t = takenDepthTile;
    if (!t) return EMPTY_U32;
    depthLoader?.ack(1);
    return new Uint32Array([t.z, t.x, t.y, t.w, t.h]);
  },
  depthPixels() {
    const px = takenDepthTile ? new Uint8Array(takenDepthTile.buffer) : EMPTY_U8;
    takenDepthTile = null;
    return px;
  },
  // auxiliary perception (#262/#263), night lightmaps (e/), and foreground cutouts (fg/)
  auxManifest() { return auxChannel.manifestText; },
  auxWant(keys) { auxChannel.want(keys); },
  auxTake() { return auxChannel.take(); },
  auxPixels() { return auxChannel.pixels(); },
  nightManifest() { return nightChannel.manifestText; },
  nightWant(keys) { nightChannel.want(keys); },
  nightTake() { return nightChannel.take(); },
  nightPixels() { return nightChannel.pixels(); },
  fgManifest() { return fgChannel.manifestText; },
  fgWant(keys) { fgChannel.want(keys); },
  fgTake() { return fgChannel.take(); },
  fgPixels() { return fgChannel.pixels(); },
  // device tier (#70): 'low' on constrained mobile devices unless ?tier= overrides it
  deviceTier() { return deviceTier; },
  tierDebug() { return debug ? state.stats?.tier ?? deviceTier : null; },
  occlusionDebug() { return debug ? state.stats?.occlusion_debug ?? null : null; },
  // live layers (#155): the open connection's id (0 = none), its queued frames, sends, close
  liveConn() { return live ? live.conn : 0; },
  liveTake() { return live?.take() ?? EMPTY_U8; },
  liveSend(bytes) { live?.send(bytes); },
  liveClose() { live?.close(); },
  // smoke test hooks, ?debug=1 only: the last stats, and dropping one Delta to force a seq gap
  liveDebug() { return debug ? { stats: state.stats?.live ?? null, socket: live?.stats() ?? null } : null; },
  liveDropNext() { if (debug) state.mod?.live_drop_next?.(); },
  // ?debug=1 only: the sun and the map's tint from the last stats (#59)
  lightDebug() { return debug ? state.stats?.light ?? null : null; },
  // ?debug=1 only: the planes drawn, with plane and shadow centres in CSS px (#58)
  planesDebug() { return debug ? state.stats?.planes ?? null : null; },
  // ?debug=1 only: the ships drawn, with group, wake and masked count (#57)
  shipsDebug() { return debug ? state.stats?.ships ?? null : null; },
  // ?debug=1 only: landmarks & seasonal easter eggs state (#79)
  eggsDebug() { return debug ? state.stats?.eggs ?? null : null; },
  // ?debug=1 only: the weather drawn (rain, wind, cloud mask) and which layers are on (#60)
  skyDebug() { return debug ? state.stats?.sky ?? null : null; },
  // the cloud mask's satellite image time, Unix ms (0: none), for the About sheet (#60)
  sky(imageMs) { setSatTime(imageMs); },
  // ?debug=1 only: the tide drawn (level, waves, edge, trend) and whether the layer is on (#61)
  tideDebug() { return debug ? state.stats?.tide ?? null : null; },
  // ?debug=1 only: the beach life simulation counts (kiosks, umbrellas, people, walkers, #67)
  beachDebug() { return debug ? state.stats?.beach ?? null : null; },
  // the tide drawn, for the About sheet (#61): {"level":m|null,"wave":m,"trend":1|-1|0}
  tide(json) { setTide(json); },
  marks: state.marks,
  goTo(x, y, scale, animate = false) {
    state.mod?.go_to?.(x, y, scale, animate);
  },
  stats(json) {
    if (!debug) return;
    try { state.stats = JSON.parse(json); } catch (e) { pushError(`bad stats json: ${e}`); }
    render();
  },
  event(name, json) {
    state.marks[name] = Math.round(performance.now());
    if (name === 'first_frame') { progress(0.9); setReducedMotion(); setCompass(state.mod?.north_deg?.()); }
    if (name === 'first_tile' && !first.tile) {
      first.tile = true;
      progress(0.96);
      reporter.timing('first_tile', state.backend, state.marks.first_tile);
      // fade once the view is complete, or soon after the first tile at the latest
      revealTimer = setTimeout(reveal, 1200);
    }
    if (name === 'viewport_complete' && !first.complete) {
      first.complete = true;
      clearTimeout(revealTimer);
      reveal();
      reporter.timing('viewport_complete', state.backend, state.marks.viewport_complete);
    }
    if (name === 'view_complete') {
      try { state.marks.view_complete_seq = JSON.parse(json).seq; } catch { /* ignore */ }
    }
    if (name === 'bench_done') {
      try { showBench(JSON.parse(json)); } catch (e) { pushError(e); }
    }
    render();
  },
  // a single tap or click on the map, pyramid px (#42)
  tap(x, y, scale) {
    if (root.dataset.phase !== 'map') return;
    setPin(null);
    places.tap(x, y, scale).catch((e) => pushError(`places: ${e}`));
  },
  // a single tap on a live aircraft (#58): the wasm's hit test won over the buildings
  aircraft(json) {
    if (root.dataset.phase !== 'map') return;
    setPin(null);
    try { places.aircraft(JSON.parse(json)); } catch (e) { pushError(`aircraft: ${e}`); }
  },
  // a single tap on a live ship (#57): the wasm's hit test won over the map
  ship(json) {
    if (root.dataset.phase !== 'map') return;
    setPin(null);
    try { places.ship(JSON.parse(json)); } catch (e) { pushError(`ship: ${e}`); }
  },
  // a single tap on a landmark easter egg (#79, Cama de Anchieta)
  landmark(json) {
    if (root.dataset.phase !== 'map') return;
    setPin(null);
    try { places.landmark(JSON.parse(json)); } catch (e) { pushError(`landmark: ${e}`); }
  },
  view(x, y, scale, min, max) {
    if (state.view) {
      state.view[0] = x;
      state.view[1] = y;
      state.view[2] = scale;
    } else {
      state.view = [x, y, scale];
    }
    places.view(x, y, scale);
    placePin();
    if (pendingPlace && root.dataset.phase === 'map') openPendingPlace();
    // the address bar follows the view once the visitor has moved it (#41)
    if (userMoved) scheduleViewUrl();
    // called every frame while the camera moves: touch the DOM only when a limit flips
    const atMin = scale <= min * 1.001;
    const atMax = scale >= max * 0.999;
    const lim = (atMin ? 1 : 0) | (atMax ? 2 : 0);
    if (lim !== state.limits) {
      state.limits = lim;
      zoomInBtn.setAttribute('aria-disabled', String(atMin));
      zoomOutBtn.setAttribute('aria-disabled', String(atMax));
    }
  },
};

const panicPattern = /\bpanicked at\b|RuntimeError:\s*unreachable/i;
function onError(msg) {
  pushError(msg);
  render();
  if (state.marks.first_frame) {
    if (panicPattern.test(String(msg))) reporter.error('wasm_panic', state.backend);
    return;
  }
  // Some WebGPU implementations expose an adapter Bevy can't use (missing limits / features).
  // If the auto-picked WebGPU build dies before its first frame, retry once with WebGL2.
  if (!forced && state.backend === 'webgpu') {
    reporter.error('backend_init_failure', 'webgpu');
    location.replace(linkFor({ backend: 'webgl2', fallback: 'webgpu-failed' }));
    return;
  }
  if (state.backend) fail(msg);
}
const controlFlow = (m) => String(m).includes('Using exceptions for control flow');
window.addEventListener('error', (e) => { if (!controlFlow(e.message)) onError(e.message || e.error); });
window.addEventListener('unhandledrejection', (e) => {
  const m = e.reason?.message ?? e.reason;
  if (!controlFlow(m)) onError(m);
});
function safeStr(a) {
  try { return String(a); } catch { return '[unstringifiable]'; }
}
const origError = console.error.bind(console);
console.error = (...args) => {
  const text = args.map(safeStr).join(' ');
  pushError(text);
  if (state.marks.first_frame && /\bpanicked at\b/i.test(text)) {
    reporter.error('wasm_panic', state.backend);
  }
  origError(...args);
};

const canvas = $('bevy');
canvas.addEventListener('webglcontextlost', () => {
  state.contextLost++;
  reporter.error('webgl_context_loss', state.backend || 'webgl2');
  render();
});
// WebGPU reports device loss on the GPUDevice, which wgpu owns: wrap requestDevice so the
// overlay sees it too (M6 in the protocol).
let uncapturedRenderTimer = 0;
function scheduleUncapturedRender() {
  if (uncapturedRenderTimer) return;
  uncapturedRenderTimer = setTimeout(() => {
    uncapturedRenderTimer = 0;
    render();
  }, 250);
}
if (window.GPUAdapter?.prototype?.requestDevice) {
  const requestDevice = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    const device = await requestDevice.apply(this, args);
    device.lost.then((info) => {
      if (info.reason === 'destroyed') return;
      state.contextLost++;
      pushError(`GPU device lost: ${info.message}`);
      reporter.error('webgl_context_loss', state.backend || 'webgpu');
      render();
    });
    device.addEventListener('uncapturederror', (e) => {
      pushError(`GPU error: ${e.error?.message}`);
      scheduleUncapturedRender();
    });
    return device;
  };
}
document.addEventListener('gesturestart', (e) => e.preventDefault()); // iOS page pinch
document.addEventListener('contextmenu', (e) => { if (e.target === canvas) e.preventDefault(); });

// ---------------------------------------------------------------- controls
const STEP = 1.6;
const animate = () => !reduceMotion.matches;
const cmd = (name, ...args) => {
  if (root.dataset.phase !== 'map') return;
  markMoved();
  state.mod?.[name]?.(...args, animate());
};
canvas.addEventListener('pointerdown', markMoved, { passive: true });
canvas.addEventListener('wheel', markMoved, { passive: true });
const zoomIn = () => cmd('zoom_by', 1 / STEP);
const zoomOut = () => cmd('zoom_by', STEP);
const home = () => cmd('go_home');
const disabled = (el) => el.getAttribute('aria-disabled') === 'true';
$('zoom-in').onclick = (e) => { if (!disabled(e.currentTarget)) zoomIn(); };
$('zoom-out').onclick = (e) => { if (!disabled(e.currentTarget)) zoomOut(); };
$('home').onclick = home;

const about = $('about');
const aboutBtn = $('about-btn');
function openAbout() {
  if (about.open) return;
  about.showModal();
  loadProgress();
}
function closeAbout() {
  if (about.open) about.close();
}
aboutBtn.onclick = openAbout;

// the open modal sheet, if any: the rest of the page is inert under it
const topSheet = () => (about.open ? about : searchDlg.open ? searchDlg : null);

// ---------------------------------------------------------------- share (#41)
// Phones get the system share sheet; elsewhere the link is copied and a toast says so.
const coarse = matchMedia('(pointer: coarse)');
function shareUrl() {
  let s = state.view ? withParam('', 'view', formatView(...state.view)) : '';
  if (places.selected()) s = withParam(s, 'b', places.selected());
  if (search.list().length) s = withParam(s, 'list', search.list().join(','));
  const lang = getParam(location.search, 'lang');
  if (lang) s = withParam(s, 'lang', lang);
  return new URL(location.pathname + s, location.href).href;
}
function copyLink(text) {
  const legacy = () => {
    // inside the sheet: showModal makes the rest of the page inert
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.className = 'sr';
    (topSheet() ?? document.body).appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = document.execCommand('copy'); } catch { ok = false; }
    ta.remove();
    return ok;
  };
  if (!navigator.clipboard?.writeText) return Promise.resolve(legacy());
  return navigator.clipboard.writeText(text).then(() => true, legacy);
}
let toastTimer = 0;
function toast(msg) {
  const el = $('toast');
  clearTimeout(toastTimer);
  // While the modal About sheet is open the rest of the page is inert and drawn under it, so
  // the toast moves into the sheet (the top layer) and back to the body when the sheet closes.
  const host = topSheet() ?? document.body;
  const show = () => {
    // the sheet may have closed in the frame we waited: then the toast belongs in the body
    if (el.parentNode !== document.body && !el.parentNode?.open) document.body.appendChild(el);
    el.textContent = msg;
    el.classList.add('on');
    toastTimer = setTimeout(() => {
      el.classList.remove('on');
      toastTimer = setTimeout(() => { el.textContent = ''; }, 400);
    }, 2600);
  };
  if (el.parentNode === host) { show(); return; }
  el.textContent = '';
  host.appendChild(el);
  // a frame later, so screen readers have seen the (empty) live region before it changes
  requestAnimationFrame(show);
}
async function shareView() {
  if (userMoved) writeViewUrl();
  const url = shareUrl();
  if (navigator.share && coarse.matches) {
    try {
      await navigator.share({ title: 'Itaverso', text: t('share-text', 'Itanhaém no Itaverso, um mapa ilustrado'), url });
      closeAbout();
      return;
    } catch (e) {
      if (e?.name === 'AbortError') return; // the visitor closed the share sheet
    }
  }
  const ok = await copyLink(url);
  closeAbout();
  // after the sheet closes, so the live region is not inert when it changes
  requestAnimationFrame(() => toast(ok ? t('copied', 'Link copiado') : t('copy-fail', 'Copie o link na barra de endereço')));
}
$('share').onclick = shareView;

// ---------------------------------------------------------------- search and lists (#43)
const searchDlg = $('search');
const searchBtn = $('search-btn');
const sharedList = parseList(getParam(location.search, 'list'));
if (getParam(location.search, 'list') != null && !sharedList.length) writeParam('list', null);
// the marker on a picked street, bairro or beach, until the next tap or pick
let pin = null;
function setPin(p) {
  pin = p;
  pinEl.hidden = !p;
  placePin();
}
function placePin() {
  if (!pin || !state.view) return;
  const [x, y, s] = state.view;
  pinEl.style.transform = `translate(${(pin[0] - x) / s + vpW / 2}px, ${(pin[1] - y) / s + vpH / 2}px)`;
}
// streets close up, bairros, beaches and rivers a little further out (world px per CSS px)
const PICK_SCALE = { highway: 1.5, 'place=suburb': 3, 'place=neighbourhood': 3, 'place=quarter': 3, 'natural=beach': 3, 'waterway=river': 3, 'natural=water': 3 };
// an absolute move (the wasm clamps it to the zoom and pan limits), so a pick made while the
// camera is still easing lands on the result
const goTo = ([px, py], scale) => cmd('go_to', px, py, scale);
function pick(e) {
  setPin(null);
  if (e.r) {
    places.open(e.i, { center: true, region: e.r })
      .then((ok) => { if (ok === false && e.p) { goTo(e.p, 1); setPin(e.p); } })
      .catch((err) => pushError(`places: ${err}`));
    return;
  }
  if (!e.p) return;
  places.close();
  goTo(e.p, PICK_SCALE[e.k] ?? 2);
  setPin(e.p);
  canvas.focus({ preventScroll: true });
}
async function shareList(ids) {
  let s = withParam('', 'list', ids.join(','));
  const lang = getParam(location.search, 'lang');
  if (lang) s = withParam(s, 'lang', lang);
  const url = new URL(location.pathname + s, location.href).href;
  if (navigator.share && coarse.matches) {
    try {
      await navigator.share({ title: 'Itaverso', text: t('list-text', 'Lugares de Itanhaém no Itaverso'), url });
      return;
    } catch (err) {
      if (err?.name === 'AbortError') return;
    }
  }
  const ok = await copyLink(url);
  toast(ok ? t('copied', 'Link copiado') : t('copy-fail', 'Copie o link na barra de endereço'));
}
const search = initSearch({
  base: new URL('./assets/places/', location.href).href,
  en,
  dialog: searchDlg,
  list: sharedList,
  pick,
  shareList,
  dropList: () => writeParam('list', null),
});
function openSearch() {
  if (root.dataset.phase !== 'map') return;
  closeAbout();
  search.open();
}
searchBtn.onclick = openSearch;
trapTab(searchDlg);
searchDlg.addEventListener('close', toastHome);
// ---------------------------------------------------------------- support (#72)
// The Pix key is copied with the share link's helper; the sheet stays open.
$('pix-copy').onclick = async () => {
  const ok = await copyLink($('pix-key').textContent.trim());
  if (!ok) getSelection()?.selectAllChildren($('pix-key'));
  toast(ok ? t('pix-copied', 'Chave Pix copiada') : t('pix-fail', 'Selecione a chave para copiar'));
};
$('about-close').onclick = closeAbout;
// a tap on the backdrop (outside the sheet) closes it; Esc is native to <dialog>
about.addEventListener('click', (e) => {
  const r = about.getBoundingClientRect();
  const inside = e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
  if (!inside) closeAbout();
});
// when a modal sheet closes, the toast goes back to the body (or to a sheet still open)
function toastHome() {
  const el = $('toast');
  const host = topSheet() ?? document.body;
  if (el.parentNode !== host) host.appendChild(el);
}
about.addEventListener('close', () => {
  aboutBtn.focus({ preventScroll: true });
  toastHome();
});
// keep Tab inside a modal sheet (showModal makes the page inert; this also stops focus
// leaving to the browser chrome and back in at the top of the page)
function trapTab(dlg) {
  dlg.addEventListener('keydown', (e) => {
    if (e.key !== 'Tab') return;
    const f = [...dlg.querySelectorAll('a[href], button:not([disabled]), input:not([disabled])')].filter((el) => !el.closest('[hidden]'));
    if (!f.length) return;
    const [a, z] = [f[0], f.at(-1)];
    const at = document.activeElement;
    if (e.shiftKey && (at === a || at === dlg)) { e.preventDefault(); z.focus(); }
    else if (!e.shiftKey && (at === z || !dlg.contains(at))) { e.preventDefault(); a.focus(); }
  });
}
trapTab(about);

window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !about.open && !search.isOpen() && (places.selected() || $('place').open)) {
    e.preventDefault();
    places.close();
    canvas.focus({ preventScroll: true });
    return;
  }
  if (about.open || search.isOpen() || e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.target instanceof HTMLElement && e.target.closest('input, textarea, select')) return;
  if (e.key === '/') {
    e.preventDefault();
    openSearch();
    return;
  }
  const pan = Math.round(Math.min(innerWidth, innerHeight) * 0.25);
  const act = {
    '+': zoomIn, '=': zoomIn, '-': zoomOut, '_': zoomOut, '−': zoomOut, 0: home,
    ArrowLeft: () => cmd('pan_by', -pan, 0), ArrowRight: () => cmd('pan_by', pan, 0),
    ArrowUp: () => cmd('pan_by', 0, -pan), ArrowDown: () => cmd('pan_by', 0, pan),
  }[e.key];
  if (!act) return;
  // arrows on a focused button keep their meaning for screen-reader users
  if (e.key.startsWith('Arrow') && e.target instanceof HTMLButtonElement) return;
  e.preventDefault();
  act();
});

let progressLoaded = false;
function loadProgress() {
  if (progressLoaded) return;
  progressLoaded = true;
  fetch('./progress/progress.json')
    .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`progress.json ${r.status}`))))
    .then((p) => {
      const pct = Number(p.percent);
      if (!Number.isFinite(pct)) return;
      const shownPct = pct >= 1 ? Math.floor(pct) : Math.round(pct * 10) / 10;
      $('pct').textContent = new Intl.NumberFormat(en ? 'en' : 'pt-BR', { style: 'percent', maximumFractionDigits: 1 }).format(shownPct / 100);
      $('progress').hidden = false;
      requestAnimationFrame(() => requestAnimationFrame(() => { $('meter').style.width = `${Math.min(pct, 100)}%`; }));
    })
    .catch(() => { progressLoaded = false; });
}

// ---------------------------------------------------------------- compass (#41)
// The map never rotates: north is fixed by the grid's camera (heading 330°, pitch −45° in
// tools/grid/params.json), which the wasm turns into an on-screen angle.
function setCompass(deg) {
  if (!Number.isFinite(deg)) return;
  $('compass-rose').setAttribute('transform', `rotate(${deg} 16 16)`);
  $('compass-n').setAttribute('transform', `rotate(${-deg} 16 2.5)`);
  const label = compassLabel(Math.round(deg));
  $('compass').setAttribute('aria-label', label);
  $('compass').title = label;
}

// ---------------------------------------------------------------- start
async function pickBackend() {
  if (forced === 'webgpu' || forced === 'webgl2') return [forced, 'forced by ?backend'];
  if (q.get('fallback')) return ['webgl2', `fallback: ${q.get('fallback')}`];
  if (!('gpu' in navigator)) return ['webgl2', 'navigator.gpu missing'];
  try {
    const adapter = await navigator.gpu.requestAdapter();
    return adapter ? ['webgpu', 'navigator.gpu adapter ok'] : ['webgl2', 'requestAdapter() returned null'];
  } catch (e) {
    return ['webgl2', `requestAdapter() threw: ${e}`];
  }
}

// Streams the wasm through a TransformStream progress wrapper for compileStreaming when the
// splash progress bar is active, passing the raw Response straight to compileStreaming otherwise,
// and falling back to buffered ArrayBuffer chunks when streaming compilation is unavailable.
async function readWasmBytes(r, getExpected) {
  if (!r.body) return r.arrayBuffer();
  const reader = r.body.getReader();
  const chunks = [];
  let got = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    got += value.length;
    const expected = getExpected() || Number(r.headers.get('content-length')) || 0;
    if (expected) progress(0.2 + 0.65 * Math.min(got / expected, 1));
  }
  const out = new Uint8Array(got);
  let at = 0;
  for (const c of chunks) { out.set(c, at); at += c.length; }
  return out;
}

async function compileWasm(r, getExpected) {
  const ct = r.headers.get('content-type') || '';
  if (typeof WebAssembly.compileStreaming === 'function' && /^application\/wasm\b/i.test(ct)) {
    // Only wrap in TransformStream when the splash progress line is active and animated;
    // otherwise pass the raw Response straight to compileStreaming.
    if (
      root.dataset.phase === 'loading'
      && !reduceMotion.matches
      && typeof TransformStream === 'function'
      && r.body
    ) {
      let got = 0;
      const ts = new TransformStream({
        transform(chunk, controller) {
          got += chunk.byteLength;
          const expected = getExpected() || Number(r.headers.get('content-length')) || 0;
          if (expected) progress(0.2 + 0.65 * Math.min(got / expected, 1));
          controller.enqueue(chunk);
        },
      });
      const wrapped = new Response(r.body.pipeThrough(ts), {
        status: r.status,
        statusText: r.statusText,
        headers: { 'Content-Type': ct },
      });
      return WebAssembly.compileStreaming(wrapped);
    }
    return WebAssembly.compileStreaming(r);
  }
  const bytes = await readWasmBytes(r, getExpected);
  return WebAssembly.compile(bytes);
}

function fetchSubManifests(manifestText) {
  const optText = (flag, url) => (flag.test(manifestText)
    ? fetch(url).then((r) => (r.ok ? r.text() : '')).catch(() => '')
    : Promise.resolve(''));
  return Promise.all([
    optText(/^# depth\b/m, './assets/tiles/depth/manifest.txt'),
    optText(/^# aux\b/m, './assets/tiles/aux/manifest.txt'),
    optText(/^# night\b/m, './assets/tiles/e/manifest.txt'),
    optText(/^# fg\b/m, './assets/tiles/fg/manifest.txt'),
  ]);
}

async function main() {
  if (debug) {
    root.classList.add('debug-on');
    buildBar();
    render();
  }
  // Cosmetic sizes.json never blocks startup; populate state.sizes whenever it arrives.
  fetch('./sizes.json')
    .then((r) => (r.ok ? r.json() : null))
    .then((s) => {
      if (s) {
        state.sizes = s;
        render();
      }
    })
    .catch(() => {});

  const manifestsP = fetch('./assets/tiles/manifest.txt')
    .then((r) => (r.ok ? r.text() : Promise.reject(new Error(`manifest.txt: HTTP ${r.status}`))))
    .then((text) => {
      window.itaverso.manifestText = text;
      if (tileLoader) tileLoader.setManifest(text);
      else pendingManifest = text;
      return fetchSubManifests(text);
    });
  [state.backend, state.reason] = await pickBackend();
  if (state.backend === 'webgl2' && !hasWebGL2Support()) {
    fail('no WebGL2 context');
    return;
  }
  if (forced === 'webgpu' && !('gpu' in navigator)) {
    fail('no WebGPU adapter');
    return;
  }
  progress(0.1);
  state.marks.backend_picked = Math.round(performance.now());
  render();

  const expected = () => {
    const raw = state.sizes?.[state.backend]?.raw;
    return raw ? raw * 0.99 : 0;
  };
  const modP = import(`./${state.backend}/viewer.js`);
  const wasmUrl = `./${state.backend}/viewer_bg.wasm`;
  // Download and streaming-compile WASM in parallel with JS module and manifest fetches.
  const wasmModP = fetch(wasmUrl).then((r) => {
    if (!r.ok) throw new Error(`${wasmUrl}: HTTP ${r.status}`);
    return compileWasm(r, expected);
  });
  const [mod, wasmMod, subManifests] = await Promise.all([modP, wasmModP, manifestsP]);
  const [depthText, auxText, nightText, fgText] = subManifests;
  if (depthText) {
    window.itaverso.depthManifestText = depthText;
    pendingDepthManifest = depthText;
    startTileChannel({
      base: new URL('./assets/tiles/depth/', location.href).href,
      pathPrefix: 'd',
      concurrency: 4,
      ready: readyDepthTiles,
      wantedRank: depthWantedRank,
    }).then((l) => {
      depthLoader = l;
      if (pendingDepthManifest) l.setManifest(pendingDepthManifest);
      pendingDepthManifest = null;
      if (pendingDepthWant) l.want(pendingDepthWant);
      pendingDepthWant = null;
    }).catch((e) => pushError(`depth loader: ${e}`));
  }
  if (auxText) auxChannel.setManifest(auxText);
  if (nightText) nightChannel.setManifest(nightText);
  if (fgText) fgChannel.setManifest(fgText);
  state.mod = mod;
  state.marks.js_loaded = Math.round(performance.now());
  render();

  state.wasm = await state.mod.default({ module_or_path: wasmMod });
  progress(0.85);
  state.marks.wasm_started = Math.round(performance.now());
  render();
}

main().catch((e) => {
  // winit uses an exception for control flow on some versions; ignore that one.
  if (controlFlow(e)) return;
  onError(e);
  if (!state.backend || state.backend === 'webgl2' || forced) fail(e);
});
