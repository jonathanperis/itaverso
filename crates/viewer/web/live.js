// Live layers connection (#155): one WebSocket to itaverso-server (crates/server).
//
// The page connects only when it names a server: `?live=ws://127.0.0.1:8080/ws` for local runs,
// otherwise `<meta name="itaverso-live" content="wss://…">` (set at deploy, #30). With neither,
// `loader.js` never even loads this file: no socket, nothing on screen, no console output.
//
// Frames are FlatBuffers (crates/proto/schema/live.fbs), one per binary message. This file does
// not parse them: it queues what arrives for the wasm, which takes them a few per frame
// (`take`), decodes them and sends `Subscribe` back (`send`), like the tile bridge in tiles.js.
//
// * Reconnects after a drop with capped exponential backoff: 1 s, doubling to 60 s, with a
//   little jitter; back to 1 s once a connection delivers its first frame (so a server that
//   accepts and drops at once is not hammered every second).
// * Pauses while the tab is hidden (closes the socket, no retries) and reconnects at once when
//   it is visible again.
// * `close()` (the wasm calls it on `Error { Closing }`) closes the socket and reconnects with
//   backoff, so a restarting server is picked up without a reload.
// * `conn` is the id of the open connection (a new one after each reconnect), 0 while closed:
//   the wasm subscribes again whenever it changes.

import { resolveLiveUrl } from './report.js';

export const BACKOFF_MIN_MS = 1000;
export const BACKOFF_MAX_MS = 60_000;
/// More frames or bytes than this waiting (the wasm stopped taking them) are dropped; the wasm
/// sees the `seq` gap and asks for a fresh Snapshot.
export const MAX_QUEUE = 512;
export const MAX_FRAME_BYTES = 1024 * 1024;
export const MAX_QUEUE_BYTES = 4 * 1024 * 1024;
export const HEALTHY_MS = 10_000;
export const VISIBILITY_COOLDOWN_MS = 1000;

/// The server URL for this page, or null: `?live=` wins over the meta tag when allowed by the
/// page's origin rules. Only ws: and wss: URLs count; anything else (or `?live=off`) means no
/// live layer.
export function liveUrl(search, metaContent, hostname) {
  return resolveLiveUrl(search, metaContent, hostname)?.href ?? null;
}

/// Backoff before reconnect attempt `n` (0 = first retry), ms, without jitter.
export function backoffMs(n) {
  return Math.min(BACKOFF_MAX_MS, BACKOFF_MIN_MS * 2 ** Math.max(0, n));
}

export function createLiveSocket({ url, doc = document, WS = WebSocket }) {
  let ws = null;
  let conn = 0; // id of the open connection, 0 when closed
  let nextId = 1;
  let attempt = 0; // failed attempts since the last sustained healthy connection
  let timer = 0;
  let healthyTimer = 0;
  let lastVisConnect = 0;
  let paused = doc.visibilityState === 'hidden';
  let queue = [];
  let qHead = 0;
  let queuedBytes = 0;
  const stats = { opens: 0, closes: 0, dropped: 0, received: 0 };

  const qLen = () => queue.length - qHead;
  function clearQueue() {
    queue.length = 0;
    qHead = 0;
    queuedBytes = 0;
  }
  function enqueue(frame) {
    if (qLen() >= MAX_QUEUE || queuedBytes + frame.byteLength > MAX_QUEUE_BYTES) {
      stats.dropped += qLen();
      clearQueue();
    }
    queue.push(frame);
    queuedBytes += frame.byteLength;
  }
  function dequeue() {
    if (qHead >= queue.length) return null;
    const frame = queue[qHead];
    queue[qHead] = undefined;
    qHead++;
    queuedBytes -= frame.byteLength;
    if (qHead >= queue.length) {
      queue.length = 0;
      qHead = 0;
      queuedBytes = 0;
    } else if (qHead >= 64 && qHead * 2 >= queue.length) {
      queue = queue.slice(qHead);
      qHead = 0;
    }
    return frame;
  }

  function connect() {
    clearTimeout(timer);
    timer = 0;
    if (ws || paused) return;
    let s;
    try {
      s = new WS(url);
    } catch {
      // e.g. ws:// from an https page: retry later like any failed connection
      retry();
      return;
    }
    s.binaryType = 'arraybuffer';
    ws = s;
    const id = nextId++;
    s.onopen = () => {
      if (ws !== s) return;
      clearQueue();
      conn = id;
      stats.opens++;
      clearTimeout(healthyTimer);
      healthyTimer = setTimeout(() => {
        healthyTimer = 0;
        if (ws === s && conn === id) attempt = 0;
      }, HEALTHY_MS);
    };
    s.onmessage = (e) => {
      if (ws !== s) return;
      if (!(e.data instanceof ArrayBuffer) || e.data.byteLength > MAX_FRAME_BYTES) {
        stats.dropped++;
        return;
      }
      stats.received++;
      enqueue(new Uint8Array(e.data));
    };
    // onerror is always followed by onclose
    s.onerror = () => {};
    s.onclose = () => {
      if (ws !== s) return;
      clearTimeout(healthyTimer);
      healthyTimer = 0;
      ws = null;
      conn = 0;
      stats.closes++;
      retry();
    };
  }

  function retry() {
    clearTimeout(timer);
    timer = 0;
    if (paused) return;
    const d = backoffMs(attempt++);
    timer = setTimeout(connect, d * (0.9 + 0.2 * Math.random()));
  }

  function drop() {
    clearTimeout(healthyTimer);
    healthyTimer = 0;
    const s = ws;
    ws = null;
    conn = 0;
    clearQueue();
    if (s) {
      s.onopen = s.onmessage = s.onclose = s.onerror = null;
      try { s.close(1000); } catch { /* already closing */ }
      stats.closes++;
    }
  }

  doc.addEventListener('visibilitychange', () => {
    if (doc.visibilityState === 'hidden') {
      paused = true;
      clearTimeout(timer);
      timer = 0;
      drop();
    } else if (paused) {
      paused = false;
      const now = Date.now();
      const wait = VISIBILITY_COOLDOWN_MS - (now - lastVisConnect);
      if (wait > 0) {
        clearTimeout(timer);
        timer = setTimeout(() => {
          timer = 0;
          lastVisConnect = Date.now();
          connect();
        }, wait);
      } else {
        lastVisConnect = now;
        connect();
      }
    }
  });

  connect();

  return {
    get conn() { return conn; },
    take() { return dequeue(); },
    send(bytes) {
      // a view into wasm memory: copy it before it is reused
      if (ws && conn && ws.readyState === 1) ws.send(bytes.slice());
    },
    close() {
      drop();
      retry();
    },
    stats() { return { ...stats, conn, attempt, queued: qLen(), queuedBytes, paused }; },
  };
}
