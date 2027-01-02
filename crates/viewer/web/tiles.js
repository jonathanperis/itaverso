// Map tile fetcher and decoder (#135), used in a worker (`tile-worker.js`) or, where module
// workers or OffscreenCanvas are missing, on the main thread.
//
// The wasm sends the tiles it still needs, most urgent first (`want`). This keeps at most
// `concurrency` requests in flight, starts the most urgent ones first, aborts requests that
// drop out of the list, lets the browser decode the WebP (`createImageBitmap`, off the main
// thread) and hands back RGBA8 pixels, which the wasm uploads a few per frame.

//
// Tile URLs (#29): with no `host`, tiles come from the site itself, at `<base>z/x/y.webp`. With a
// `host` (the R2 bucket behind the CDN), they are content-addressed and immutable, at
// `<host>/t/z/x/y-<hash>.webp`, where the hash is the tile's input hash from `manifest.txt`. A
// redeploy then uploads only tiles that changed, and browsers and the CDN can cache them forever.
export const MAX_READY = 12;
export const FETCH_TIMEOUT_MS = 15_000;

const KEY_X_MUL = 0x100000; // 2^20
const KEY_Z_MUL = 0x10000000000; // 2^40
const ALLOWED_TILE_HOST = 'https://tiles.jonathanperis.dev';
const SAFE_HASH_RE = /^[A-Za-z0-9_-]{1,64}$/;
const TILE_CHANNELS = Object.freeze({
  t: { prefix: 't', rel: './assets/tiles/' },
  d: { prefix: 'd', rel: './assets/tiles/depth/' },
  x: { prefix: 'x', rel: './assets/tiles/aux/' },
  e: { prefix: 'e', rel: './assets/tiles/e/' },
  fg: { prefix: 'fg', rel: './assets/tiles/fg/' },
});

export function packTileKey(z, x, y) {
  return z * KEY_Z_MUL + x * KEY_X_MUL + y;
}

export function tileHashes(manifestText) {
  const m = new Map();
  if (!manifestText) return m;
  const len = manifestText.length;
  let pos = 0;
  while (pos < len) {
    let nl = manifestText.indexOf('\n', pos);
    if (nl === -1) nl = len;
    let i = pos;
    pos = nl + 1;
    while (i < nl && manifestText.charCodeAt(i) <= 32) i++;
    if (i >= nl || manifestText.charCodeAt(i) === 35 /* '#' */) continue;
    const z0 = i;
    while (i < nl && manifestText.charCodeAt(i) > 32) i++;
    const z1 = i;
    while (i < nl && manifestText.charCodeAt(i) <= 32) i++;
    const x0 = i;
    while (i < nl && manifestText.charCodeAt(i) > 32) i++;
    const x1 = i;
    while (i < nl && manifestText.charCodeAt(i) <= 32) i++;
    const y0 = i;
    while (i < nl && manifestText.charCodeAt(i) > 32) i++;
    const y1 = i;
    while (i < nl && manifestText.charCodeAt(i) <= 32) i++;
    const h0 = i;
    while (i < nl && manifestText.charCodeAt(i) > 32) i++;
    if (i > h0) {
      const z = Number(manifestText.slice(z0, z1));
      const x = Number(manifestText.slice(x0, x1));
      const y = Number(manifestText.slice(y0, y1));
      const hash = manifestText.slice(h0, i);
      if (
        Number.isInteger(z) && Number.isInteger(x) && Number.isInteger(y) &&
        z >= 0 && x >= 0 && y >= 0 && SAFE_HASH_RE.test(hash)
      ) {
        m.set(packTileKey(z, x, y), hash);
      }
    }
  }
  return m;
}

export function createTileLoader({
  host = '',
  pathPrefix = 't',
  concurrency = 6,
  maxReady = MAX_READY,
  initialUnconsumed = 0,
  timeoutMs = FETCH_TIMEOUT_MS,
  retryBaseMs = 1000,
  premultiply = false,
  onTile,
  onError,
}) {
  const channel = TILE_CHANNELS[pathPrefix] || TILE_CHANNELS.t;
  const safeHost = host === ALLOWED_TILE_HOST ? ALLOWED_TILE_HOST : '';
  const safeBase = new URL(channel.rel, import.meta.url).href;
  let hashes = null; // from manifest.txt, needed only with a host
  let lastManifest = null;
  const urlFor = (key, z, x, y) => {
    const iz = Math.trunc(z);
    const ix = Math.trunc(x);
    const iy = Math.trunc(y);
    const h = safeHost && hashes?.get(key);
    return h
      ? `${safeHost}/${channel.prefix}/${iz}/${ix}/${iy}-${encodeURIComponent(h)}.webp`
      : `${safeBase}${iz}/${ix}/${iy}.webp`;
  };
  let want = []; // packed integer keys, most urgent first
  let wantSet = new Set();
  const inflight = new Map(); // packed key -> AbortController
  // delivered or failed: not fetched again while it stays in the list (the wasm drops a tile
  // from its list once it has it; a later eviction puts it back and it is fetched again)
  const done = new Set();
  const failures = new Map(); // packed key -> failed attempts; retried with backoff, at most 3 times
  const retryTimers = new Map(); // packed key -> timeoutId
  let unconsumed = Math.max(0, initialUnconsumed);
  let canvas = null;
  let ctx = null;

  function clearRetryTimer(key) {
    const tid = retryTimers.get(key);
    if (tid !== undefined) {
      clearTimeout(tid);
      retryTimers.delete(key);
    }
  }

  function pixels(bitmap) {
    try {
      const { width: w, height: h } = bitmap;
      if (!canvas || canvas.width !== w || canvas.height !== h) {
        canvas = typeof OffscreenCanvas !== 'undefined'
          ? new OffscreenCanvas(w, h)
          : Object.assign(document.createElement('canvas'), { width: w, height: h });
        ctx = canvas.getContext('2d', { willReadFrequently: true, alpha: true });
      }
      ctx.globalCompositeOperation = 'copy';
      ctx.drawImage(bitmap, 0, 0);
      return { w, h, data: ctx.getImageData(0, 0, w, h).data };
    } finally {
      bitmap.close?.();
    }
  }

  async function load(key) {
    const ac = new AbortController();
    inflight.set(key, ac);
    let timedOut = false;
    const timeoutId = setTimeout(() => {
      timedOut = true;
      ac.abort();
    }, timeoutMs);
    try {
      const y = key % KEY_X_MUL;
      const x = ((key - y) / KEY_X_MUL) % KEY_X_MUL;
      const z = (key - y - x * KEY_X_MUL) / KEY_Z_MUL;
      const r = await fetch(urlFor(key, z, x, y), { signal: ac.signal });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      if (ac.signal.aborted) return;
      const blob = await r.blob();
      if (ac.signal.aborted) return;
      const bitmap = await createImageBitmap(blob, {
        premultiplyAlpha: premultiply ? 'premultiply' : 'none',
        colorSpaceConversion: 'none',
      });
      if (ac.signal.aborted) { bitmap.close?.(); return; }
      const { w, h, data } = pixels(bitmap);
      done.add(key);
      failures.delete(key);
      clearRetryTimer(key);
      unconsumed++;
      onTile({ z, x, y, w, h, buffer: data.buffer });
    } catch (e) {
      if ((!ac.signal.aborted || timedOut) && wantSet.has(key)) {
        // a dropped or timed-out connection should not leave a hole: retry with backoff, then give up
        // while the tile stays in the list (a broken tile is not retried in a loop)
        const n = (failures.get(key) || 0) + 1;
        failures.set(key, n);
        done.add(key);
        clearRetryTimer(key);
        if (n <= 3) {
          const tid = setTimeout(() => {
            retryTimers.delete(key);
            if (wantSet.has(key)) {
              done.delete(key);
              pump();
            }
          }, retryBaseMs * 2 ** (n - 1));
          retryTimers.set(key, tid);
        } else {
          onError?.();
        }
      }
    } finally {
      clearTimeout(timeoutId);
      if (inflight.get(key) === ac) inflight.delete(key);
      pump();
    }
  }

  function pump() {
    for (const key of want) {
      if (inflight.size >= concurrency || unconsumed + inflight.size >= maxReady) break;
      if (!inflight.has(key) && !done.has(key)) load(key);
    }
  }

  return {
    setManifest(textOrMap) {
      if (!host) return;
      if (textOrMap instanceof Map) { hashes = textOrMap; lastManifest = null; return; }
      if (textOrMap === lastManifest) return;
      lastManifest = textOrMap;
      hashes = tileHashes(textOrMap);
    },
    // flat [z, x, y, ...]
    want(flat) {
      want = [];
      wantSet = new Set();
      for (let i = 0; i + 2 < flat.length; i += 3) {
        const key = packTileKey(flat[i], flat[i + 1], flat[i + 2]);
        if (!wantSet.has(key)) {
          wantSet.add(key);
          want.push(key);
        }
      }
      for (const [key, ac] of inflight) {
        if (!wantSet.has(key)) { ac.abort(); inflight.delete(key); }
      }
      for (const key of done) {
        if (!wantSet.has(key)) {
          done.delete(key);
          failures.delete(key);
          clearRetryTimer(key);
        }
      }
      for (const [key, tid] of retryTimers) {
        if (!wantSet.has(key)) {
          clearTimeout(tid);
          retryTimers.delete(key);
        }
      }
      pump();
    },
    ack(n = 1) {
      if (n > 0) {
        unconsumed = Math.max(0, unconsumed - n);
        pump();
      }
    },
    stats() { return { inflight: inflight.size, queued: want.length, unconsumed, retries: retryTimers.size }; },
  };
}
