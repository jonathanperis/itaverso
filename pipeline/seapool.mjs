// Worker pool for procedural sea regions (#137): the open sea of the whole coverage
// rectangle is ~170 cores of 896 px of per-pixel noise, which takes minutes on one
// thread. Workers compute the untinted sea (sea.mjs seaRegionFloat); the caller adds the
// tint field. Deterministic: the result does not depend on the number of workers.
import os from "node:os";
import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { seaRegionFloat } from "./sea.mjs";

if (!isMainThread) {
  parentPort.on("message", ({ id, X0, Y0, w, h }) => {
    const r = seaRegionFloat(X0, Y0, w, h);
    parentPort.postMessage({ id, rgb: r.rgb, keep: r.keep }, [r.rgb.buffer, r.keep.buffer]);
  });
}

/** Compute many regions [{ X0, Y0, w, h }] in parallel; resolves to [{ rgb, keep }] in order. */
export async function seaRegions(jobs, threads = Math.max(1, Math.min(8, (os.availableParallelism?.() ?? os.cpus().length) - 1))) {
  if (!jobs.length) return [];
  const n = Math.min(threads, jobs.length), out = new Array(jobs.length);
  let next = 0;
  await Promise.all(Array.from({ length: n }, () => new Promise((resolve, reject) => {
    const w = new Worker(fileURLToPath(import.meta.url));
    const feed = () => {
      if (next >= jobs.length) { w.terminate().then(resolve, reject); return; }
      const id = next++;
      w.postMessage({ id, ...jobs[id] });
    };
    w.on("message", (m) => { out[m.id] = { rgb: m.rgb, keep: m.keep }; feed(); });
    w.on("error", reject);
    feed();
  })));
  return out;
}
