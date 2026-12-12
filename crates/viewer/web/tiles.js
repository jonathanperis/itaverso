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
export function tileHashes(manifestText) {
  const m = new Map();
  for (const line of manifestText.split('\n')) {
    if (!line || line.startsWith('#')) continue;
    const [z, x, y, h] = line.trim().split(/\s+/);
    if (h) m.set(`${z}/${x}/${y}`, h);
  }
  return m;
}

export function createTileLoader({ base, host = '', pathPrefix = 't', concurrency = 6, premultiply = false, onTile, onError }) {
  let hashes = null; // from manifest.txt, needed only with a host
  const urlFor = (key) => {
    const h = host && hashes?.get(key);
    return h ? `${host}/${pathPrefix}/${key}-${h}.webp` : `${base}${key}.webp`;
  };
  let want = []; // keys "z/x/y", most urgent first
  let wantSet = new Set();
  const inflight = new Map(); // key -> AbortController
  // delivered or failed: not fetched again while it stays in the list (the wasm drops a tile
  // from its list once it has it; a later eviction puts it back and it is fetched again)
  const done = new Set();
  const failures = new Map(); // key -> failed attempts; retried with backoff, at most 3 times
  let canvas = null;
  let ctx = null;

  function pixels(bitmap) {
    const { width: w, height: h } = bitmap;
    if (!canvas || canvas.width !== w || canvas.height !== h) {
      canvas = typeof OffscreenCanvas !== 'undefined'
        ? new OffscreenCanvas(w, h)
        : Object.assign(document.createElement('canvas'), { width: w, height: h });
      ctx = canvas.getContext('2d', { willReadFrequently: true, alpha: true });
    }
    ctx.clearRect(0, 0, w, h);
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close?.();
    return { w, h, data: ctx.getImageData(0, 0, w, h).data };
  }

  async function load(key) {
    const ac = new AbortController();
    inflight.set(key, ac);
    try {
      const r = await fetch(urlFor(key), { signal: ac.signal });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      const blob = await r.blob();
      const bitmap = await createImageBitmap(blob, {
        premultiplyAlpha: premultiply ? 'premultiply' : 'none',
        colorSpaceConversion: 'none',
      });
      if (ac.signal.aborted) { bitmap.close?.(); return; }
      const { w, h, data } = pixels(bitmap);
      const [z, x, y] = key.split('/').map(Number);
      done.add(key);
      failures.delete(key);
      onTile({ z, x, y, w, h, buffer: data.buffer });
    } catch (e) {
      if (!ac.signal.aborted) {
        // a dropped connection should not leave a hole: retry after 1 s, 2 s, 4 s, then give up
        // while the tile stays in the list (a broken tile is not retried in a loop)
        const n = (failures.get(key) || 0) + 1;
        failures.set(key, n);
        done.add(key);
        if (n <= 3) setTimeout(() => { done.delete(key); pump(); }, 1000 * 2 ** (n - 1));
        else onError?.();
      }
    } finally {
      if (inflight.get(key) === ac) inflight.delete(key);
      pump();
    }
  }

  function pump() {
    for (const key of want) {
      if (inflight.size >= concurrency) break;
      if (!inflight.has(key) && !done.has(key)) load(key);
    }
  }

  return {
    setManifest(text) { hashes = tileHashes(text); },
    // flat [z, x, y, ...]
    want(flat) {
      want = [];
      for (let i = 0; i + 2 < flat.length; i += 3) want.push(`${flat[i]}/${flat[i + 1]}/${flat[i + 2]}`);
      wantSet = new Set(want);
      for (const [key, ac] of inflight) {
        if (!wantSet.has(key)) { ac.abort(); inflight.delete(key); }
      }
      for (const key of done) if (!wantSet.has(key)) { done.delete(key); failures.delete(key); }
      pump();
    },
    stats() { return { inflight: inflight.size, queued: want.length }; },
  };
}
