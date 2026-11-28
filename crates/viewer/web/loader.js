// Itaverso viewer loader.
// Picks the WebGPU build when `navigator.gpu` gives us an adapter, otherwise the
// WebGL2 build; `?backend=webgpu|webgl2` forces one. Also hosts the stats overlay:
// the wasm calls `itaverso.stats(json)` twice a second and `itaverso.event(name, json)`.

const q = new URLSearchParams(location.search);
const forced = q.get('backend');
const hud = document.getElementById('hud');
const bar = document.getElementById('bar');
const resultEl = document.getElementById('result');

const state = {
  backend: null,
  reason: '',
  marks: { loader: Math.round(performance.now()) },
  stats: null,
  sizes: null,
  wasm: null,
  errors: [],
  contextLost: 0,
  bench: null,
};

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
  hide.onclick = () => document.body.classList.toggle('hidden');
  bar.appendChild(hide);
}

function copyText(t) {
  (navigator.clipboard?.writeText(t) ?? Promise.reject()).catch(() => {
    const ta = document.createElement('textarea');
    ta.value = t;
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
  };
}

function render() {
  const s = state.stats;
  const m = state.marks;
  const size = state.sizes?.[state.backend];
  const lines = [];
  lines.push(`<b>Itaverso</b> · <b>${state.backend ?? '?'}</b>${s?.adapter ? ` · ${s.adapter}` : ''}`);
  if (s) {
    lines.push(`fps <b>${s.fps.toFixed(0)}</b> · 10 s ${fmtPct(s.all)} · panning ${fmtPct(s.moving)}`);
    lines.push(`sprites <b>${s.n}</b> · occlusion ${s.occlusion ? 'on' : 'off'} · level z${s.z}`);
    const t = s.tiles;
    lines.push(`tiles ${t.loaded}/${t.wanted} · shown ${t.visible} · cache ${t.cache} · req ${t.requested} · evict ${t.evicted}`);
    lines.push(`canvas ${s.canvas[0]}×${s.canvas[1]} @${s.dpr}x · depth ${s.depth[0]}×${s.depth[1]}`);
  }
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

window.itaverso = {
  // pyramid tile list (tiles/manifest.txt from crates/tiler), read once by the wasm at start
  manifestText: '',
  manifest() { return window.itaverso.manifestText; },
  stats(json) {
    try { state.stats = JSON.parse(json); } catch (e) { state.errors.push(`bad stats json: ${e}`); }
    render();
  },
  event(name, json) {
    state.marks[name] = Math.round(performance.now());
    if (name === 'bench_done') {
      try { showBench(JSON.parse(json)); } catch (e) { state.errors.push(String(e)); }
    }
    render();
  },
};

function onError(msg) {
  state.errors.push(String(msg));
  render();
  // Some WebGPU implementations expose an adapter Bevy can't use (missing limits / features).
  // If the auto-picked WebGPU build dies before its first frame, retry once with WebGL2.
  if (!forced && state.backend === 'webgpu' && !state.marks.first_frame) {
    location.replace(linkFor({ backend: 'webgl2', fallback: 'webgpu-failed' }));
  }
}
window.addEventListener('error', (e) => onError(e.message || e.error));
window.addEventListener('unhandledrejection', (e) => onError(e.reason?.message ?? e.reason));
const origError = console.error.bind(console);
console.error = (...args) => { state.errors.push(args.map(String).join(' ')); origError(...args); };

const canvas = document.getElementById('bevy');
canvas.addEventListener('webglcontextlost', () => { state.contextLost++; render(); });
// WebGPU reports device loss on the GPUDevice, which wgpu owns: wrap requestDevice so the
// overlay sees it too (M6 in the protocol).
if (window.GPUAdapter?.prototype?.requestDevice) {
  const requestDevice = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...args) {
    const device = await requestDevice.apply(this, args);
    device.lost.then((info) => {
      if (info.reason === 'destroyed') return;
      state.contextLost++;
      state.errors.push(`GPU device lost: ${info.message}`);
      render();
    });
    device.addEventListener('uncapturederror', (e) => { state.errors.push(`GPU error: ${e.error?.message}`); render(); });
    return device;
  };
}
document.addEventListener('gesturestart', (e) => e.preventDefault()); // iOS page pinch
document.addEventListener('contextmenu', (e) => e.preventDefault());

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

async function main() {
  buildBar();
  fetch('./sizes.json').then((r) => (r.ok ? r.json() : null)).then((s) => { state.sizes = s; render(); }).catch(() => {});
  const manifest = fetch('./assets/tiles/manifest.txt')
    .then((r) => (r.ok ? r.text() : Promise.reject(new Error(`manifest.txt: HTTP ${r.status}`))));
  [state.backend, state.reason] = await pickBackend();
  window.itaverso.manifestText = await manifest;
  state.marks.backend_picked = Math.round(performance.now());
  render();
  const mod = await import(`./${state.backend}/viewer.js`);
  state.marks.js_loaded = Math.round(performance.now());
  state.wasm = await mod.default({ module_or_path: `./${state.backend}/viewer_bg.wasm` });
  state.marks.wasm_started = Math.round(performance.now());
  render();
}

main().catch((e) => {
  // winit uses an exception for control flow on some versions; ignore that one.
  if (String(e).includes('Using exceptions for control flow')) return;
  onError(e);
});
