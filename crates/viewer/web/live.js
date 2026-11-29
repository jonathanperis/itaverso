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

export const BACKOFF_MIN_MS = 1000;
export const BACKOFF_MAX_MS = 60_000;
/// More frames than this waiting (the wasm stopped taking them) are dropped; the wasm sees the
/// `seq` gap and asks for a fresh Snapshot.
export const MAX_QUEUE = 512;

/// The server URL for this page, or null: `?live=` wins over the meta tag. Only ws: and wss:
/// URLs count; anything else (or `?live=off`) means no live layer.
export function liveUrl(search, metaContent) {
  const p = new URLSearchParams(search).get('live');
  const raw = (p ?? metaContent ?? '').trim();
  if (!raw) return null;
  try {
    const u = new URL(raw);
    return u.protocol === 'ws:' || u.protocol === 'wss:' ? u.href : null;
  } catch {
    return null;
  }
}

/// Backoff before reconnect attempt `n` (0 = first retry), ms, without jitter.
export function backoffMs(n) {
  return Math.min(BACKOFF_MAX_MS, BACKOFF_MIN_MS * 2 ** Math.max(0, n));
}

export function createLiveSocket({ url, doc = document, WS = WebSocket }) {
  let ws = null;
  let conn = 0; // id of the open connection, 0 when closed
  let nextId = 1;
  let attempt = 0; // failed attempts since the last open
  let timer = 0;
  let paused = doc.visibilityState === 'hidden';
  const queue = [];
  const stats = { opens: 0, closes: 0, dropped: 0, received: 0 };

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
      queue.length = 0;
      conn = id;
      stats.opens++;
    };
    s.onmessage = (e) => {
      if (ws !== s || typeof e.data === 'string') return;
      stats.received++;
      attempt = 0;
      if (queue.length >= MAX_QUEUE) {
        stats.dropped += queue.length;
        queue.length = 0;
      }
      queue.push(new Uint8Array(e.data));
    };
    // onerror is always followed by onclose
    s.onerror = () => {};
    s.onclose = () => {
      if (ws !== s) return;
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
    const s = ws;
    ws = null;
    conn = 0;
    queue.length = 0;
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
      attempt = 0;
      connect();
    }
  });

  connect();

  return {
    get conn() { return conn; },
    take() { return queue.shift() ?? null; },
    send(bytes) {
      // a view into wasm memory: copy it before it is reused
      if (ws && conn && ws.readyState === 1) ws.send(bytes.slice());
    },
    close() {
      drop();
      retry();
    },
    stats() { return { ...stats, conn, attempt, queued: queue.length, paused }; },
  };
}
