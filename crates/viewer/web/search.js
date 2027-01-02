// Search and shareable lists (#43).
//
// * Data: `assets/places/search.json` from tools/places/build_places.py, fetched the first
//   time the search sheet opens. One entry per findable thing: the clickable features of the
//   place panel (#42, with their region `r`) and named streets, bairros, beaches and rivers
//   (a point `p` to move the camera to). `list` is the curated "Lugares" list.
// * Matching is local, accent- and case-insensitive: every word of the query must start a word
//   of the entry (its names first, then its type, address and bairro). "itanhaem" finds
//   "Itanhaém", "matriz" finds "Igreja Matriz de Santana". No request leaves the site.
// * `?list=<id>,<id>,...` (OSM ids, like `?b=`) opens the sheet on a list someone shared; it
//   stays in the address bar until the visitor dismisses that list.
// * The sheet is a modal <dialog>: Esc closes it and focus comes back; the input is an ARIA
//   combobox and the results a listbox, walked with the arrow keys.

import { typeLabel, validId } from './places.js';

const MAX_RESULTS = 30;
export const MAX_LIST = 30;
const MAX_QUERY_CHARS = 128;
const MAX_QUERY_TOKENS = 12;
const MAX_LIST_RAW = 2048;

// ---------------------------------------------------------------- pure helpers (tested in smoke.mjs)

const LATIN_EXTRA = 'aaaaaaæceeeeiiiiðnooooo øuuuuyþßaaaaaaæceeeeiiiiðnooooo øuuuuyþy'
  + 'aaaaaaccccccccddđđeeeeeeeeeegggggggghhħħiiiiiiiiiıĳĳjjkkĸllllllŀŀłłnnnnnnŉŋŋooooooœœrrrrrrssssssssttttŧŧuuuuuuuuuuuuwwyyyzzzzzzſ'
  + 'ƀɓƃƃƅƅɔƈƈɖɗƌƌƍǝəɛƒƒɠɣƕɩɨƙƙƚƛɯɲƞɵooƣƣƥƥʀƨƨʃƪƫƭƭʈuuʊʋƴƴƶƶʒƹƹƺƻƽƽƾƿǀǁǂǃǆǆǆǉǉǉǌǌǌaaiioouuuuuuuuuuǝaaaaææǥǥggkkooooʒʒjǳǳǳggƕƿnnaaææøøaaaaeeeeiiiioooorrrruuuussttȝȝhhƞȡȣȣȥȥaaeeooooooooyyȴȵȶȷȸȹⱥȼȼƚⱦȿɀɂɂƀʉʌɇɇɉɉɋɋɍɍɏɏ';

const FOLD_LUT = new Uint16Array(0x0250);
FOLD_LUT.fill(32);
for (let c = 48; c <= 57; c++) FOLD_LUT[c] = c;
for (let c = 65; c <= 90; c++) FOLD_LUT[c] = c + 32;
for (let c = 97; c <= 122; c++) FOLD_LUT[c] = c;
FOLD_LUT[0x27] = 0; // '
FOLD_LUT[0x60] = 0; // `
FOLD_LUT[0xB4] = 0; // ´
for (const c of [0xAA, 0xB2, 0xB3, 0xB5, 0xB9, 0xBA, 0xBC, 0xBD, 0xBE]) FOLD_LUT[c] = c;
for (let c = 0xC0; c <= 0x024F; c++) FOLD_LUT[c] = LATIN_EXTRA.charCodeAt(c - 0xC0);

function foldSlow(s) {
  return String(s ?? '')
    .normalize('NFD')
    .replace(/\p{M}+/gu, '')
    .toLowerCase()
    .replace(/['’`´]/g, '')
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
}

/** Lower case, no accents, letters and digits only, single spaces. */
export function fold(s) {
  let str = String(s ?? '');
  if (str.length > MAX_QUERY_CHARS) str = str.slice(0, MAX_QUERY_CHARS);
  const len = str.length;
  if (len === 0) return '';
  let out = '';
  let pendingSpace = false;
  for (let i = 0; i < len; i++) {
    const code = str.charCodeAt(i);
    if (code === 0x2019) continue; // ’
    if (code >= 0x0250) return foldSlow(str);
    const mapped = FOLD_LUT[code];
    if (mapped === 0) continue;
    if (mapped === 32) {
      if (out.length > 0) pendingSpace = true;
      continue;
    }
    if (pendingSpace) {
      out += ' ';
      pendingSpace = false;
    }
    out += String.fromCharCode(mapped);
  }
  return out;
}
const words = (s) => {
  const f = fold(s);
  return f ? f.split(' ') : [];
};

// [pt, en] for the things that have no place panel (`k` in the index)
const KINDS = {
  highway: ['Rua', 'Street'],
  'place=suburb': ['Bairro', 'Neighbourhood'], 'place=neighbourhood': ['Bairro', 'Neighbourhood'], 'place=quarter': ['Bairro', 'Neighbourhood'],
  'place=square': ['Praça', 'Square'], 'place=locality': ['Lugar', 'Place'], 'place=island': ['Ilha', 'Island'], 'place=islet': ['Ilhota', 'Islet'],
  'natural=beach': ['Praia', 'Beach'], 'natural=peak': ['Morro', 'Hill'], 'natural=hill': ['Morro', 'Hill'], 'natural=water': ['Rio', 'River'],
  'natural=wood': ['Mata', 'Woods'], 'natural=river_mouth': ['Foz do rio', 'River mouth'],
  'waterway=river': ['Rio', 'River'], 'waterway=stream': ['Córrego', 'Stream'], 'waterway=canal': ['Canal', 'Canal'],
  'waterway=waterfall': ['Cachoeira', 'Waterfall'],
};
const KIND_FALLBACK = { place: ['Lugar', 'Place'], natural: ['Natureza', 'Nature'], waterway: ['Rio', 'Waterway'] };

/** What the entry is, in words: a street, a bairro, a beach, or the panel's type label. */
export function kindLabel(e, en) {
  const i = en ? 1 : 0;
  if (e.k) return (KINDS[e.k] ?? KIND_FALLBACK[e.k.split('=')[0]] ?? KINDS['place=locality'])[i];
  return typeLabel(e, en);
}

/** The entry's display name in this language (an unnamed shop is its type). */
export function entryName(e, en) {
  return (en && e.e) || e.n || kindLabel(e, en);
}

const KIND_WORDS_CACHE = new Map();

function kindWords(e) {
  const key = `${e.k ?? ''}\0${e.t ?? ''}\0${e.b ?? ''}`;
  let kw = KIND_WORDS_CACHE.get(key);
  if (!kw) {
    kw = words(kindLabel(e, false)).concat(words(kindLabel(e, true)));
    KIND_WORDS_CACHE.set(key, kw);
  }
  return kw;
}

function prepareEntry(e) {
  if (e._n) return e;
  e._f = fold(e.n || '');
  const n = e._f ? e._f.split(' ') : [];
  if (e.e) {
    const fe = fold(e.e);
    if (fe) for (const w of fe.split(' ')) n.push(w);
  }
  if (e.o) {
    for (const alias of e.o) {
      if (!alias) continue;
      const fa = fold(alias);
      if (fa) for (const w of fa.split(' ')) n.push(w);
    }
  }
  e._n = n;
  const x = kindWords(e).slice();
  if (e.a) {
    const fa = fold(e.a);
    if (fa) for (const w of fa.split(' ')) x.push(w);
  }
  if (e.s) {
    const fs = fold(e.s);
    if (fs) for (const w of fs.split(' ')) x.push(w);
  }
  e._x = x;
  return e;
}

const INDEX_CACHE = new WeakMap();

function indexEntry(state, e) {
  prepareEntry(e);
  const { b2 } = state;
  const add = (w) => {
    if (w.length < 2) return;
    const k2 = w.slice(0, 2);
    let arr = b2.get(k2);
    if (!arr) b2.set(k2, [e]);
    else if (arr[arr.length - 1] !== e) arr.push(e);
  };
  for (const w of e._n) add(w);
  for (const w of e._x) add(w);
}

function ensureB1(state, entries) {
  if (state.b1) return state.b1;
  const b1 = new Map();
  for (const e of entries) {
    const add = (w) => {
      const k1 = w[0];
      let arr = b1.get(k1);
      if (!arr) b1.set(k1, [e]);
      else if (arr[arr.length - 1] !== e) arr.push(e);
    };
    for (const w of e._n) add(w);
    for (const w of e._x) add(w);
  }
  state.b1 = b1;
  return b1;
}

function getIndex(entries) {
  let state = INDEX_CACHE.get(entries);
  if (!state || state.len !== entries.length) {
    state = { idx: 0, len: entries.length, b1: null, b2: new Map() };
    INDEX_CACHE.set(entries, state);
  }
  if (state.idx < entries.length) state.b1 = null;
  while (state.idx < entries.length) {
    indexEntry(state, entries[state.idx++]);
  }
  return state;
}

function scheduleIndex(entries) {
  if (!entries.length) return;
  let state = INDEX_CACHE.get(entries);
  if (!state || state.len !== entries.length) {
    state = { idx: 0, len: entries.length, b1: null, b2: new Map() };
    INDEX_CACHE.set(entries, state);
  }
  if (state.idx >= entries.length) return;
  const idle = typeof requestIdleCallback === 'function'
    ? (fn) => requestIdleCallback(fn)
    : (fn) => setTimeout(() => {
      const endMs = performance.now() + 8;
      fn({ timeRemaining: () => endMs - performance.now() });
    }, 0);
  function step(deadline) {
    if (INDEX_CACHE.get(entries) !== state || state.len !== entries.length) return;
    do {
      const end = Math.min(entries.length, state.idx + 250);
      while (state.idx < end) indexEntry(state, entries[state.idx++]);
    } while (state.idx < entries.length && deadline.timeRemaining() > 2);
    if (state.idx < entries.length) idle(step);
  }
  idle(step);
}

/**
 * Entries matching `query`, best first: every query word must start a word of the entry's
 * names (or of its type, address and bairro). Names beat other fields, a name that starts
 * with the query beats one that only contains it, landmarks and places with a panel beat
 * streets, then shorter names win.
 */
export function search(entries, query, { limit = MAX_RESULTS } = {}) {
  const rawQuery = String(query ?? '');
  const rawTokens = words(rawQuery.length > MAX_QUERY_CHARS ? rawQuery.slice(0, MAX_QUERY_CHARS) : rawQuery);
  const q = rawTokens.length > 1 ? [...new Set(rawTokens)].slice(0, MAX_QUERY_TOKENS) : rawTokens;
  if (!q.length || !entries.length) return [];
  const state = getIndex(entries);
  let pool = null;
  for (const t of q) {
    let bucket;
    if (t.length >= 2) {
      bucket = state.b2.get(t.slice(0, 2));
    } else {
      bucket = ensureB1(state, entries).get(t[0]);
    }
    if (!bucket) return [];
    if (!pool || bucket.length < pool.length) pool = bucket;
  }
  const fq = q.join(' ');
  const out = [];
  for (const e of pool) {
    let score = 0;
    let ok = true;
    for (const t of q) {
      if (e._n.includes(t)) score += 4;
      else if (e._n.some((w) => w.startsWith(t))) score += 3;
      else if (e._x.some((w) => w.startsWith(t))) score += 1;
      else { ok = false; break; }
    }
    if (!ok) continue;
    if (e._f.startsWith(fq)) score += 3;
    if (e.l) score += 3;
    if (e.r) score += 1;
    if (e.k && e.k !== 'highway') score += 1;
    out.push([score, e]);
  }
  out.sort((a, b) => b[0] - a[0] || a[1]._f.length - b[1]._f.length || (a[1]._f < b[1]._f ? -1 : a[1]._f > b[1]._f ? 1 : 0));
  return out.slice(0, limit).map(([, e]) => e);
}

/** The ids of a `?list=` value: valid OSM ids, no repeats, at most MAX_LIST. */
export function parseList(v) {
  const out = [];
  let raw = String(v ?? '');
  if (raw.length > MAX_LIST_RAW) raw = raw.slice(0, MAX_LIST_RAW);
  try { raw = decodeURIComponent(raw); } catch { /* a stray %: use it as it is */ }
  if (raw.length > MAX_LIST_RAW) raw = raw.slice(0, MAX_LIST_RAW);
  const seen = new Set();
  for (const s of raw.split(',')) {
    const id = s.trim();
    if (validId(id) && !seen.has(id)) {
      seen.add(id);
      out.push(id);
      if (out.length >= MAX_LIST) break;
    }
  }
  return out;
}

// ---------------------------------------------------------------- words
const WORDS = {
  pt: {
    loading: 'Carregando…', none: (q) => `Nada encontrado para “${q}”.`, failed: 'A busca não carregou. Tente de novo.',
    count: (n) => (n === 1 ? '1 resultado' : `${n} resultados`), places: 'Lugares', shared: 'Lista compartilhada',
    'share-list': 'Compartilhar lista', 'drop-list': 'Esquecer esta lista', missing: 'Alguns lugares desta lista não estão no mapa.',
  },
  en: {
    loading: 'Loading…', none: (q) => `Nothing found for “${q}”.`, failed: 'Search did not load. Try again.',
    count: (n) => (n === 1 ? '1 result' : `${n} results`), places: 'Places', shared: 'Shared list',
    'share-list': 'Share list', 'drop-list': 'Forget this list', missing: 'Some places in this list are not on the map.',
  },
};
const ICONS = {
  place: '<path d="M12 20.5s-6-5.6-6-10.5a6 6 0 0 1 12 0c0 4.9-6 10.5-6 10.5z"/><circle cx="12" cy="10" r="2.2"/>',
  street: '<path d="M8 20 10 4M16 20 14 4"/><path d="M12 6.5v2M12 11v2M12 15.5v2"/>',
  area: '<path d="M4 17c2.5-1.6 5-1.6 8 0s5.5 1.6 8 0"/><path d="M4 12c2.5-1.6 5-1.6 8 0s5.5 1.6 8 0"/><path d="M12 7.5c2.5 1.6 5.5 1.6 8 0M4 7.5c2.5-1.6 5-1.6 8 0" opacity=".45"/>',
  share: '<path d="M12 4v11"/><path d="m7.5 8.5 4.5-4.5 4.5 4.5"/><path d="M6 12v7h12v-7"/>',
  x: '<path d="M7 7l10 10M17 7 7 17"/>',
};
const svg = (name) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;

// ---------------------------------------------------------------- runtime

/**
 * opts: { base, en, dialog, list (?list= ids or []), pick(entry), shareList(ids), dropList() }
 * Returns { open(), close(), isOpen(), showList() }.
 */
export function initSearch(opts) {
  const w = WORDS[opts.en ? 'en' : 'pt'];
  const dlg = opts.dialog;
  const input = dlg.querySelector('#search-input');
  const box = dlg.querySelector('#search-results');
  const status = dlg.querySelector('#search-status');
  let shared = opts.list.slice();
  let data = null; // { all, byId, list }
  let loading = null;
  let items = []; // entries behind the options, in order
  let optionEls = []; // cached [role=option] elements matching items
  let active = -1;
  let renderRaf = 0;

  function load() {
    if (data) return Promise.resolve(data);
    if (!loading) {
      loading = fetch(`${opts.base}search.json`)
        .then((r) => (r.ok ? r.json() : Promise.reject(new Error(`search.json ${r.status}`))))
        .then((j) => {
          const all = j && j.v === 1 && Array.isArray(j.f) ? j.f : [];
          data = { all, byId: new Map(all.map((e) => [e.i, e])), list: Array.isArray(j.list) ? j.list : [] };
          scheduleIndex(all);
          return data;
        })
        .catch((e) => { loading = null; throw e; });
    }
    return loading;
  }

  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };

  function option(e, n) {
    const li = el('li', 'opt');
    li.id = `search-opt-${n}`;
    li.setAttribute('role', 'option');
    li.setAttribute('aria-selected', 'false');
    li.dataset.n = String(n);
    const ico = el('span', 'ico');
    const fallbackIcon = e.r ? 'place' : e.k === 'highway' ? 'street' : 'area';
    if (e.img) {
      const thumb = document.createElement('img');
      thumb.className = 'thumb';
      thumb.width = 40;
      thumb.height = 40;
      thumb.loading = 'lazy';
      thumb.decoding = 'async';
      thumb.alt = '';
      thumb.src = `${opts.base}${e.img}`;
      thumb.onerror = () => { ico.innerHTML = svg(fallbackIcon); };
      ico.append(thumb);
    } else {
      ico.innerHTML = svg(fallbackIcon);
    }
    const txt = el('span', 'txt');
    const name = entryName(e, opts.en);
    const kind = kindLabel(e, opts.en);
    txt.append(el('span', 'nm', name));
    const sub = [kind !== name ? kind : null, e.a || e.s].filter(Boolean).join(' · ');
    if (sub) txt.append(el('span', 'sub', sub));
    li.append(ico, txt);
    return li;
  }

  function group(title, entries, tools) {
    const head = el('li', 'grp');
    head.setAttribute('role', 'presentation');
    const h = el('span', 'h', title);
    h.id = `search-grp-${box.children.length}`;
    head.append(h);
    if (tools) head.append(tools);
    box.append(head);
    for (const e of entries) {
      const li = option(e, items.length);
      box.append(li);
      optionEls.push(li);
      items.push(e);
    }
  }

  function toolButton(icon, label, onClick) {
    const b = el('button', 'btn mini');
    b.type = 'button';
    b.setAttribute('aria-label', label);
    b.title = label;
    b.innerHTML = svg(icon);
    b.addEventListener('click', onClick);
    return b;
  }

  function setActive(n, { scroll = true } = {}) {
    if (active >= 0 && optionEls[active]) optionEls[active].setAttribute('aria-selected', 'false');
    active = n;
    if (n >= 0 && optionEls[n]) {
      optionEls[n].setAttribute('aria-selected', 'true');
      input.setAttribute('aria-activedescendant', optionEls[n].id);
      if (scroll) optionEls[n].scrollIntoView({ block: 'nearest' });
    } else {
      input.removeAttribute('aria-activedescendant');
    }
  }

  function render() {
    if (renderRaf) { cancelAnimationFrame(renderRaf); renderRaf = 0; }
    box.replaceChildren();
    items = [];
    optionEls = [];
    active = -1;
    input.removeAttribute('aria-activedescendant');
    if (!data) { status.textContent = w.loading; input.setAttribute('aria-expanded', 'false'); return; }
    const q = input.value.trim();
    if (q) {
      const found = search(data.all, q);
      for (const e of found) {
        const li = option(e, items.length);
        box.append(li);
        optionEls.push(li);
        items.push(e);
      }
      status.textContent = found.length ? w.count(found.length) : w.none(q);
      status.classList.toggle('empty', !found.length);
    } else {
      status.textContent = '';
      status.classList.remove('empty');
      if (shared.length) {
        const have = shared.map((i) => data.byId.get(i)).filter(Boolean);
        const tools = el('span', 'tools');
        tools.append(
          toolButton('share', w['share-list'], () => opts.shareList(shared)),
          toolButton('x', w['drop-list'], () => { shared = []; opts.dropList(); render(); input.focus(); }),
        );
        group(w.shared, have, tools);
        if (have.length < shared.length) {
          const li = el('li', 'note', w.missing);
          li.setAttribute('role', 'presentation');
          box.append(li);
        }
      }
      const tools = el('span', 'tools');
      tools.append(toolButton('share', w['share-list'], () => opts.shareList(data.list)));
      group(w.places, data.list.map((i) => data.byId.get(i)).filter(Boolean), tools);
    }
    input.setAttribute('aria-expanded', String(items.length > 0));
  }

  function choose(n) {
    const e = items[n];
    if (!e) return;
    close();
    opts.pick(e);
  }

  function scheduleRender() {
    if (renderRaf) return;
    renderRaf = requestAnimationFrame(() => {
      renderRaf = 0;
      render();
    });
  }

  input.addEventListener('input', scheduleRender);
  // on the sheet, not just the input: a shared list opens with the sheet focused, and the arrows
  // walk it from there too (the active option stays tied to the input, the combobox)
  dlg.addEventListener('keydown', (e) => {
    if (e.isComposing || e.target instanceof HTMLButtonElement) return;
    const n = items.length;
    if (e.target !== input && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) input.focus({ preventScroll: true });
    if (e.key === 'ArrowDown' && n) { e.preventDefault(); setActive((active + 1) % n); }
    else if (e.key === 'ArrowUp' && n) { e.preventDefault(); setActive(active <= 0 ? n - 1 : active - 1); }
    else if (e.key === 'Home' && n && e.ctrlKey) { e.preventDefault(); setActive(0); }
    else if (e.key === 'End' && n && e.ctrlKey) { e.preventDefault(); setActive(n - 1); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      if (n) choose(active >= 0 ? active : 0);
    }
  });
  box.addEventListener('click', (e) => {
    const li = e.target instanceof Element ? e.target.closest('[role=option]') : null;
    if (li) choose(Number(li.dataset.n));
  });
  // a pointer over an option makes it the active one, without scrolling the list under the pointer
  box.addEventListener('pointermove', (e) => {
    const li = e.target instanceof Element ? e.target.closest('[role=option]') : null;
    if (li) {
      const idx = Number(li.dataset.n);
      if (idx !== active) setActive(idx, { scroll: false });
    }
  });
  dlg.querySelector('#search-close').addEventListener('click', () => close());
  // a tap on the backdrop (outside the sheet) closes it
  dlg.addEventListener('click', (e) => {
    const r = dlg.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) close();
  });
  dlg.addEventListener('submit', (e) => e.preventDefault());

  // `typing`: focus the input (the visitor asked to search); otherwise the sheet itself, so a
  // shared list opening on load does not pop up a phone's keyboard
  function open({ typing = true } = {}) {
    if (!dlg.open) dlg.showModal();
    if (typing) {
      input.focus();
      input.select();
    } else {
      dlg.focus({ preventScroll: true });
    }
    render();
    load().then(render, () => { status.textContent = w.failed; });
  }
  function close() {
    if (renderRaf) { cancelAnimationFrame(renderRaf); renderRaf = 0; }
    if (dlg.open) dlg.close();
  }

  return {
    open: () => open(),
    close,
    isOpen: () => dlg.open,
    list: () => shared.slice(),
    /** Opens the sheet on the shared list (`?list=` on load), with an empty query. */
    showList() {
      input.value = '';
      open({ typing: false });
    },
  };
}
