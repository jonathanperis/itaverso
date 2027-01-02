// Worker side of the tile loader (#135): fetch + decode off the main thread, pixels back
// as transferable ArrayBuffers. See tiles.js.
import { createTileLoader } from './tiles.js';

let loader = null;
self.onmessage = (e) => {
  if (e.origin && e.origin !== self.location.origin) return;
  const m = e.data;
  if (!m || typeof m !== 'object') return;
  if (m.type === 'init') {
    if (typeof OffscreenCanvas === 'undefined' || typeof createImageBitmap === 'undefined') {
      self.postMessage({ type: 'unsupported' });
      return;
    }
    loader = createTileLoader({
      host: m.host,
      pathPrefix: m.pathPrefix || 't',
      concurrency: m.concurrency,
      maxReady: m.maxReady,
      premultiply: !!m.premultiply,
      onTile: (t) => self.postMessage({ type: 'tile', ...t }, [t.buffer]),
      onError: () => self.postMessage({ type: 'tile_error' }),
    });
    self.postMessage({ type: 'ready' });
  } else if (m.type === 'manifest') {
    loader?.setManifest(m.text);
  } else if (m.type === 'want') {
    loader?.want(m.keys);
  } else if (m.type === 'ack') {
    loader?.ack(m.n);
  }
};
