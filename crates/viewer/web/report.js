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

const LOOPBACK_HOSTS = new Set(['localhost', '127.0.0.1', '[::1]', '::1']);

function isLoopbackHost(hostname) {
  return LOOPBACK_HOSTS.has(String(hostname ?? '').toLowerCase());
}

function parseWsUrl(raw) {
  const s = String(raw ?? '').trim();
  if (!s) return null;
  try {
    const u = new URL(s);
    return u.protocol === 'ws:' || u.protocol === 'wss:' ? u : null;
  } catch {
    return null;
  }
}

/**
 * Resolve the allowed WebSocket URL from `?live=` and `<meta name="itaverso-live">`, or null.
 * On non-loopback origins, `?live=` may only be `off` or match the exact protocol+host of
 * `metaContent`. On loopback hosts (`localhost`, `127.0.0.1`, `[::1]`), loopback targets are
 * also allowed for local testing.
 */
export function resolveLiveUrl(
  search,
  metaContent,
  hostname = typeof location !== 'undefined' && location?.hostname ? location.hostname : 'localhost',
) {
  const p = new URLSearchParams(search).get('live');
  const metaUrl = parseWsUrl(metaContent);
  if (p == null) return metaUrl;
  const trimmed = p.trim();
  if (!trimmed || trimmed.toLowerCase() === 'off') return null;
  const candidate = parseWsUrl(trimmed);
  if (!candidate) return null;
  if (metaUrl && candidate.protocol === metaUrl.protocol && candidate.host === metaUrl.host) {
    return candidate;
  }
  if (isLoopbackHost(hostname) && isLoopbackHost(candidate.hostname)) {
    return candidate;
  }
  return null;
}

/**
 * Derive the server's `POST /report` endpoint from `?live=` or `<meta name="itaverso-live">`,
 * or null when reporting is disabled. Any query string or hash is stripped.
 */
export function reportUrl(search, metaContent, hostname) {
  const wsUrl = resolveLiveUrl(search, metaContent, hostname);
  if (!wsUrl) return null;
  const u = new URL(wsUrl.href);
  if (u.protocol === 'ws:') u.protocol = 'http:';
  else if (u.protocol === 'wss:') u.protocol = 'https:';
  else return null;
  u.pathname = u.pathname.replace(/\/ws\/?$/, '').replace(/\/+$/, '') + '/report';
  u.search = '';
  u.hash = '';
  return u.href;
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
