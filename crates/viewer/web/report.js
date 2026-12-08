// Cookieless, zero-PII client error and load-timing reporting (#73).
//
// Sends coarse aggregates to `POST /report` on the configured live server (`?live=` or
// `<meta name="itaverso-live">`) without cookies, localStorage IDs, page URLs, query
// strings (`?view=`, `?b=`, `?list=`), or tile coordinates. When no live server is
// configured (local builds, pull requests, or `?live=off`), nothing is sent.

export const APP_VERSION = '0.1.0';

const ERROR_KINDS = new Set([
  'backend_init_failure',
  'wasm_panic',
  'webgl_context_loss',
  'tile_fetch_failure',
]);
const TIMING_MARKS = new Set(['first_tile', 'viewport_complete']);
const BROWSER_FAMILIES = new Set(['chrome', 'edge', 'firefox', 'safari', 'other']);
const COOLDOWN_MS = 30_000;
const MAX_PER_KIND = {
  backend_init_failure: 1,
  wasm_panic: 1,
  first_tile: 1,
  viewport_complete: 1,
  webgl_context_loss: 3,
  tile_fetch_failure: 5,
};

/**
 * Derive the server's `POST /report` endpoint from `?live=` or `<meta name="itaverso-live">`,
 * or null when reporting is disabled. Any query string or hash is stripped.
 */
export function reportUrl(search, metaContent) {
  const p = new URLSearchParams(search).get('live');
  const raw = (p ?? metaContent ?? '').trim();
  if (!raw) return null;
  try {
    const u = new URL(raw);
    if (u.protocol === 'ws:') u.protocol = 'http:';
    else if (u.protocol === 'wss:') u.protocol = 'https:';
    else return null;
    u.pathname = u.pathname.replace(/\/ws\/?$/, '').replace(/\/+$/, '') + '/report';
    u.search = '';
    u.hash = '';
    return u.href;
  } catch {
    return null;
  }
}

/** Coarse browser family only (never stores raw User-Agent or minor version). */
export function coarseBrowser(ua = '') {
  const s = String(ua ?? '');
  if (/\bEdg(?:e|A|iOS)?\//i.test(s)) return 'edge';
  if (/\b(?:Firefox|FxiOS)\//i.test(s)) return 'firefox';
  if (/\bOPR\//i.test(s)) return 'other';
  if (/\b(?:Chrome|HeadlessChrome|Chromium|CriOS)\//i.test(s)) return 'chrome';
  if (/\bSafari\//i.test(s)) return 'safari';
  return 'other';
}

export function normalizeBackend(backend) {
  const b = String(backend ?? '').toLowerCase();
  return b === 'webgpu' || b === 'webgl2' || b === 'none' ? b : 'unknown';
}

/** Build a strictly bounded, URL-free report object, or null if invalid. */
export function buildReportPayload({ kind, browser, backend, version = APP_VERSION, ms } = {}) {
  const b = String(browser ?? '').toLowerCase();
  const safeBrowser = BROWSER_FAMILIES.has(b) ? b : 'other';
  const safeBackend = normalizeBackend(backend);
  const v = String(version ?? '');
  const safeVersion = /^[A-Za-z0-9][A-Za-z0-9._+-]{0,23}$/.test(v) ? v : APP_VERSION;

  if (ERROR_KINDS.has(kind)) {
    return { kind, browser: safeBrowser, backend: safeBackend, version: safeVersion };
  }
  if (TIMING_MARKS.has(kind) && Number.isFinite(ms) && ms >= 0 && ms <= 600_000) {
    return {
      kind,
      browser: safeBrowser,
      backend: safeBackend,
      version: safeVersion,
      ms: Math.round(ms),
    };
  }
  return null;
}

function defaultSend(url, payload) {
  if (typeof fetch !== 'function') return;
  fetch(url, {
    method: 'POST',
    body: JSON.stringify(payload),
    keepalive: true,
    credentials: 'omit',
    cache: 'no-store',
  }).catch(() => {});
}

/** Create a rate-limited, cookieless client reporter (no-op when `url` is null). */
export function createReporter({
  url,
  browser = 'other',
  version = APP_VERSION,
  send = defaultSend,
  now = () => Date.now(),
} = {}) {
  const counts = new Map();
  const lastAt = new Map();

  function emit(kind, backend, ms) {
    if (!url) return false;
    const max = MAX_PER_KIND[kind];
    if (!max) return false;
    const n = counts.get(kind) || 0;
    if (n >= max) return false;
    const t = now();
    const prev = lastAt.get(kind);
    if (max > 1 && prev != null && t - prev < COOLDOWN_MS) return false;
    const payload = buildReportPayload({ kind, browser, backend, version, ms });
    if (!payload) return false;
    counts.set(kind, n + 1);
    lastAt.set(kind, t);
    send(url, payload);
    return true;
  }

  return {
    url: url || null,
    error: (kind, backend) => (ERROR_KINDS.has(kind) ? emit(kind, backend) : false),
    timing: (mark, backend, ms) => (TIMING_MARKS.has(mark) ? emit(mark, backend, ms) : false),
  };
}
