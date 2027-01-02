// Worker pool for procedural sea regions (#137) and parallel stitch/water/audit stages.
// Deterministic: results do not depend on the number of workers.
import os from "node:os";
import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { seaRegionFloat, drawSeaRegion } from "./sea.mjs";

export const defaultThreads = () => Math.max(1, Math.min(8, os.availableParallelism?.() ?? os.cpus().length));

const txOf = (...arrs) => {
  const seen = new Set();
  const list = [];
  for (const a of arrs) {
    if (!a || !a.buffer) continue;
    if (a.byteOffset !== 0 || a.byteLength !== a.buffer.byteLength) continue;
    if (!seen.has(a.buffer)) { seen.add(a.buffer); list.push(a.buffer); }
  }
  return list;
};

if (!isMainThread) {
  let waterMod = null, auditMod = null, sharpMod = null;
  const states = new Map();
  const samplers = new Map();
  const getWater = async () => (waterMod ??= await import("./water.mjs"));
  const getAudit = async () => (auditMod ??= await import("./audit.mjs"));
  const getSharp = async () => (sharpMod ??= (await import("sharp")).default);
  const getSampler = async (key) => {
    if (!key) return null;
    if (!samplers.has(key)) {
      const s = states.get(key);
      samplers.set(key, s ? (await getWater()).offsetSampler(s) : null);
    }
    return samplers.get(key);
  };

  // Serialize handling per worker so initState messages strictly precede dependent tasks.
  let queue = Promise.resolve();
  parentPort.on("message", (msg) => {
    queue = queue.then(async () => {
      const { id, kind } = msg;
      try {
        if (kind === "initState") {
          states.set(msg.key, msg.state);
          samplers.delete(msg.key);
          return;
        }
        if (kind === "sea") {
          const r = seaRegionFloat(msg.X0, msg.Y0, msg.w, msg.h);
          parentPort.postMessage({ id, result: { rgb: r.rgb, keep: r.keep } }, txOf(r.rgb, r.keep));
          return;
        }
        if (kind === "seaDraw") {
          const tint = await getSampler(msg.tintKey);
          const buf = drawSeaRegion(msg.X0, msg.Y0, msg.w, msg.h, { tint });
          const out = buf.byteOffset === 0 && buf.byteLength === buf.buffer.byteLength
            ? new Uint8Array(buf.buffer, 0, buf.byteLength)
            : Uint8Array.from(buf);
          parentPort.postMessage({ id, result: out }, txOf(out));
          return;
        }
        if (kind === "classify") {
          const { classifyCoreFromBuffers } = await getWater();
          const res = classifyCoreFromBuffers(msg.rgb, msg.filled);
          parentPort.postMessage({ id, result: res }, txOf(res));
          return;
        }
        if (kind === "tint") {
          const { collectCellWaterTintSamples } = await getWater();
          const res = collectCellWaterTintSamples(msg.i, msg.j, msg.rgb, msg.filled, msg.grid);
          if (!res) parentPort.postMessage({ id, result: null });
          else parentPort.postMessage({ id, result: res }, txOf(res.seaK, res.seaD, res.rivK, res.rivD));
          return;
        }
        if (kind === "water") {
          const { compositeWaterFromBuffers } = await getWater();
          const seaTint = await getSampler(msg.seaTintKey);
          const riverTint = await getSampler(msg.riverTintKey);
          const res = compositeWaterFromBuffers({ i: msg.i, j: msg.j, vBuf: msg.vBuf, coreRgb: msg.coreRgb, seaTint, riverTint });
          if (!res) parentPort.postMessage({ id, result: null });
          else parentPort.postMessage({ id, result: res }, txOf(res.out));
          return;
        }
        if (kind === "audit") {
          const [sharp, { auditCore }] = await Promise.all([getSharp(), getAudit()]);
          const raw = await sharp(msg.file).removeAlpha().raw().toBuffer();
          const r = auditCore(msg.i, msg.j, raw);
          parentPort.postMessage({
            id,
            result: {
              osm_water_share: r.osm_water_share,
              metrics: r.metrics,
              score: r.score,
              suspect: r.suspect,
              reasons: r.reasons,
            },
          });
          return;
        }
        if (kind === "auditCrop") {
          const [sharp, { auditCore, auditCrop }] = await Promise.all([getSharp(), getAudit()]);
          const raw = await sharp(msg.file).removeAlpha().raw().toBuffer();
          const res = auditCore(msg.i, msg.j, raw);
          await (await auditCrop(raw, res, msg.size)).toFile(msg.outFile);
          parentPort.postMessage({ id, result: true });
          return;
        }
        throw new Error(`Unknown worker task kind: ${kind}`);
      } catch (err) {
        parentPort.postMessage({ id, error: err?.stack || err?.message || String(err) });
      }
    });
  });
}

/** Persistent bounded worker pool with ordered batch mapping and shared read-only state sync. */
export function createWorkerPool(threads = defaultThreads()) {
  const n = Math.max(1, threads);
  const workers = [];
  const idle = [];
  const waiters = [];
  const pending = new Map();
  const sharedStates = new Map();
  let nextId = 1, closed = false;

  const releaseSlot = (slot) => {
    if (closed || slot.dead) return;
    const nextWaiter = waiters.shift();
    if (nextWaiter) nextWaiter.resolve(slot);
    else idle.push(slot);
  };

  const handleDeadWorker = (slot, err) => {
    if (slot.dead) return;
    slot.dead = true;
    slot.busy = false;
    const wi = workers.indexOf(slot);
    if (wi >= 0) workers.splice(wi, 1);
    const ii = idle.indexOf(slot);
    if (ii >= 0) idle.splice(ii, 1);
    for (const [id, p] of pending) {
      if (p.slot === slot) { pending.delete(id); p.reject(err); }
    }
    if (!closed && waiters.length > 0) {
      try {
        const fresh = ensureWorker();
        if (fresh) {
          const nextWaiter = waiters.shift();
          if (nextWaiter) nextWaiter.resolve(fresh);
          else idle.push(fresh);
          return;
        }
      } catch (spawnErr) {
        while (waiters.length) waiters.shift().reject(spawnErr);
        return;
      }
      if (workers.length === 0) {
        while (waiters.length) waiters.shift().reject(err);
      }
    }
  };

  const ensureWorker = () => {
    if (workers.length >= n) return null;
    const w = new Worker(fileURLToPath(import.meta.url));
    const slot = { w, sentStates: new Set(), busy: false, dead: false };
    workers.push(slot);
    w.on("message", (m) => {
      const p = pending.get(m.id);
      if (!p) return;
      pending.delete(m.id);
      slot.busy = false;
      if (m.error) p.reject(new Error(m.error));
      else p.resolve(m.result);
      releaseSlot(slot);
    });
    w.on("error", (err) => {
      handleDeadWorker(slot, err);
    });
    w.on("exit", (code) => {
      if (closed) {
        if (!slot.dead) {
          slot.dead = true;
          const wi = workers.indexOf(slot);
          if (wi >= 0) workers.splice(wi, 1);
          const ii = idle.indexOf(slot);
          if (ii >= 0) idle.splice(ii, 1);
        }
        return;
      }
      handleDeadWorker(slot, new Error(`Worker exited unexpectedly with code ${code}`));
    });
    return slot;
  };

  const acquire = () => {
    while (idle.length) {
      const slot = idle.pop();
      if (!slot.dead) return Promise.resolve(slot);
    }
    const fresh = ensureWorker();
    if (fresh) return Promise.resolve(fresh);
    return new Promise((resolve, reject) => waiters.push({ resolve, reject }));
  };

  return {
    threads: n,
    setState(key, state) {
      sharedStates.set(key, state);
      for (const slot of workers) slot.sentStates.delete(key);
    },
    async run(kind, payload, { transfer = [], stateKeys = [] } = {}) {
      if (closed) throw new Error("Worker pool is closed");
      let slot = await acquire();
      while (slot && slot.dead && !closed) slot = await acquire();
      if (!slot || closed) throw new Error("Worker pool is closed");
      slot.busy = true;
      for (const sk of stateKeys) {
        if (sk && !slot.sentStates.has(sk)) {
          slot.sentStates.add(sk);
          slot.w.postMessage({ kind: "initState", key: sk, state: sharedStates.get(sk) ?? null });
        }
      }
      const id = nextId++;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject, slot });
        try {
          slot.w.postMessage({ id, kind, ...payload }, transfer);
        } catch (err) {
          pending.delete(id);
          slot.busy = false;
          releaseSlot(slot);
          reject(err);
        }
      });
    },
    async map(items, buildTask) {
      if (!items.length) return [];
      const out = new Array(items.length);
      let idx = 0;
      const runWorker = async () => {
        while (idx < items.length) {
          const cur = idx++;
          const task = buildTask(items[cur], cur);
          out[cur] = await this.run(task.kind, task.payload, task);
        }
      };
      await Promise.all(Array.from({ length: Math.min(n, items.length) }, runWorker));
      return out;
    },
    async close() {
      if (closed) return;
      closed = true;
      const closeErr = new Error("Worker pool closed");
      while (waiters.length) waiters.shift().reject(closeErr);
      for (const [id, p] of pending) { pending.delete(id); p.reject(closeErr); }
      await Promise.all(workers.map((slot) => slot.w.terminate()));
      workers.length = 0;
      idle.length = 0;
    },
  };
}

/** Compute many regions [{ X0, Y0, w, h }] in parallel; resolves to [{ rgb, keep }] in order. */
export async function seaRegions(jobs, threads = defaultThreads()) {
  if (!jobs.length) return [];
  const pool = createWorkerPool(Math.min(threads, jobs.length));
  try {
    return await pool.map(jobs, (j) => ({ kind: "sea", payload: j }));
  } finally {
    await pool.close();
  }
}
