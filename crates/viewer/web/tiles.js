// Map tile fetcher and decoder (#135), used in a worker (`tile-worker.js`) or, where module
// workers or OffscreenCanvas are missing, on the main thread.
//
// The wasm sends the tiles it still needs, most urgent first (`want`). This keeps at most
// `concurrency` requests in flight, starts the most urgent ones first, aborts requests that
// drop out of the list, lets the browser decode the WebP (`createImageBitmap`, off the main
// thread) and hands back RGBA8 pixels, which the wasm uploads a few per frame.

export function createTileLoader({ base, concurrency = 6, onTile }) {
  let want = []; // keys "z/x/y", most urgent first
  let wantSet = new Set();
  const inflight = new Map(); // key -> AbortController
  // delivered or failed: not fetched again while it stays in the list (the wasm drops a tile
  // from its list once it has it; a later eviction puts it back and it is fetched again)
  const done = new Set();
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
      const r = await fetch(`${base}${key}.webp`, { signal: ac.signal });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      const blob = await r.blob();
      const bitmap = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
      if (ac.signal.aborted) { bitmap.close?.(); return; }
      const { w, h, data } = pixels(bitmap);
      const [z, x, y] = key.split('/').map(Number);
      done.add(key);
      onTile({ z, x, y, w, h, buffer: data.buffer });
    } catch (e) {
      if (!ac.signal.aborted) done.add(key); // a broken tile is not retried in a loop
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
    // flat [z, x, y, ...]
    want(flat) {
      want = [];
      for (let i = 0; i + 2 < flat.length; i += 3) want.push(`${flat[i]}/${flat[i + 1]}/${flat[i + 2]}`);
      wantSet = new Set(want);
      for (const [key, ac] of inflight) {
        if (!wantSet.has(key)) { ac.abort(); inflight.delete(key); }
      }
      for (const key of done) if (!wantSet.has(key)) done.delete(key);
      pump();
    },
    stats() { return { inflight: inflight.size, queued: want.length }; },
  };
}
