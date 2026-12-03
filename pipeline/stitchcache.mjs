// Incremental stitching (#125): input hashes and a content-addressed cache of stitch steps.
//
// The stitch is order-dependent: a frame is tone-matched and seamed against what the cells
// placed before it left on the canvas, and it writes its whole 1024 px frame back (64 px
// into each neighbour's core). So the result of placing cell d depends on its own frame and
// on the *outputs* of the 8-neighbours placed before it, which depend on theirs, and so on.
// A hash over the neighbours' frames alone would miss a change two cells away; a hash over
// the neighbours' output hashes (a Merkle chain in tile order) does not:
//
//   place(d) = H(code, d, frame(d), river recolour(d), [(n, out(n)) for earlier neighbours n])
//
// The later steps (OSM water composite, open sea) are keyed by a hash of the canvas region
// they read. A step whose key is in the cache is not recomputed: its stored output is
// written instead, so the canvas is the one a full stitch makes. When a change does not
// reach a neighbour (its output comes out the same), the chain stops there.
//
// The cache is a directory (STITCH_CACHE; in Actions an actions/cache entry). Losing it
// only costs time: every miss is recomputed.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const here = path.dirname(fileURLToPath(import.meta.url));
/** sha256 (hex) of strings and typed arrays. */
export const sha256 = (...parts) => {
  const h = crypto.createHash("sha256");
  for (const p of parts) h.update(typeof p === "string" ? p : Buffer.from(p.buffer, p.byteOffset, p.byteLength));
  return h.digest("hex");
};

/**
 * Hash of the stitch code and data: every module and data file the stitched pixels depend
 * on, and the image library versions. Any change to them invalidates every cached step and
 * every stored core (the next run is a full stitch).
 */
export const CODE_FILES = ["stitch.mjs", "eventone.mjs", "stitchcache.mjs", "water.mjs", "beach.mjs", "sea.mjs", "seapool.mjs", "river.mjs", "osmwater.mjs", "grid.mjs", "base.mjs",
  "order.mjs", "river.json", "sea.json", "bridges.json", "../tools/grid/params.json", "../tools/grid/cache/overpass1.json"];
const CODES = new Map();
/** Hash of pipeline files (paths relative to pipeline/) and the sharp/libvips versions. */
export function codeHash(files) {
  const k = files.join("\n");
  if (CODES.has(k)) return CODES.get(k);
  const h = crypto.createHash("sha256");
  for (const f of files) { h.update(f); h.update(fs.readFileSync(path.join(here, f))); }
  h.update(JSON.stringify({ sharp: sharp.versions }));
  const v = h.digest("hex");
  CODES.set(k, v);
  return v;
}
export const stitchCodeHash = () => codeHash(CODE_FILES);

/** Content-addressed store of stitch step outputs: raw RGB pixels (lossless WebP) + JSON. */
export class StepCache {
  /** dir = null: a cache that stores nothing; read = false: store but never hit (full stitch). */
  constructor(dir, { read = true } = {}) {
    this.dir = dir || null; this.read = read && !!dir; this.used = new Set();
    this.hits = 0; this.misses = 0; this.puts = 0; this.pending = [];
    if (this.dir) fs.mkdirSync(this.dir, { recursive: true });
  }
  _p(key, ext) { return path.join(this.dir, `${key}.${ext}`); }
  getJson(key) {
    if (!this.read) return null;
    try { const v = JSON.parse(fs.readFileSync(this._p(key, "json"), "utf8")); this.used.add(key); return v; } catch { return null; }
  }
  putJson(key, v) { if (!this.dir) return; this.used.add(key); this.puts++; fs.writeFileSync(this._p(key, "json"), JSON.stringify(v)); }
  /** { rgb (Uint8Array, or null when stored without pixels), meta, out (sha256 of rgb) } or null. */
  async get(key, width, height) {
    const e = this.getJson(key);
    if (!e) { this.misses++; return null; }
    if (!e.has_rgb) { this.hits++; return { rgb: null, meta: e.meta, out: null, extra: e.extra }; }
    try {
      const raw = await sharp(this._p(key, "webp")).removeAlpha().raw().toBuffer({ resolveWithObject: true });
      if (raw.info.width !== width || raw.info.height !== height || raw.info.channels !== 3) throw new Error("size");
      const rgb = new Uint8Array(raw.data.buffer, raw.data.byteOffset, raw.data.length);
      if (sha256(rgb) !== e.out_sha256) throw new Error("hash");
      this.hits++;
      return { rgb, meta: e.meta, out: e.out_sha256, extra: e.extra };
    } catch { this.used.delete(key); this.misses++; return null; }
  }
  /**
   * Store a step's output (pixels encoded in the background; await the returned promise or
   * flush() before relying on it). rgb may be null (metadata only).
   */
  put(key, rgb, width, height, meta, { out = rgb ? sha256(rgb) : null, extra = null } = {}) {
    if (!this.dir) return;
    this.used.add(key); this.puts++;
    const entry = { has_rgb: !!rgb, out_sha256: out, meta, extra };
    if (!rgb) { fs.writeFileSync(this._p(key, "json"), JSON.stringify(entry)); return; }
    const copy = Buffer.from(rgb.buffer.slice(rgb.byteOffset, rgb.byteOffset + rgb.byteLength)); // the caller may reuse its buffer
    // the JSON is written last: an entry without it is a miss
    this.pending.push(sharp(copy, { raw: { width, height, channels: 3 } }).webp({ lossless: true, effort: 0 }).toFile(this._p(key, "webp"))
      .then(() => fs.writeFileSync(this._p(key, "json"), JSON.stringify(entry))));
    if (this.pending.length >= 8) return this.flush();
  }
  async flush() { const p = this.pending; this.pending = []; await Promise.all(p); }
  /** Float64 arrays + JSON header. */
  getArrays(key) {
    if (!this.read) return null;
    try {
      const buf = zlib.inflateRawSync(fs.readFileSync(this._p(key, "bin")));
      const n = buf.readUInt32LE(0), head = JSON.parse(buf.subarray(4, 4 + n).toString("utf8"));
      let o = 4 + n;
      const arrays = head.lengths.map((len) => { const a = new Float64Array(len); Buffer.from(a.buffer).set(buf.subarray(o, o + len * 8)); o += len * 8; return a; });
      this.used.add(key);
      return { head: head.head, arrays };
    } catch { return null; }
  }
  putArrays(key, head, arrays) {
    if (!this.dir) return;
    this.used.add(key); this.puts++;
    const h = Buffer.from(JSON.stringify({ head, lengths: arrays.map((a) => a.length) }), "utf8"), n = Buffer.alloc(4);
    n.writeUInt32LE(h.length, 0);
    fs.writeFileSync(this._p(key, "bin"), zlib.deflateRawSync(Buffer.concat([n, h, ...arrays.map((a) => Buffer.from(a.buffer, a.byteOffset, a.byteLength))]), { level: 1 }));
  }
  /** Mark an entry as still needed without reading it. */
  keep(key) { if (this.dir) this.used.add(key); }
  /** Delete entries this run did not use, so the cache holds one map's worth. */
  prune() {
    if (!this.dir) return 0;
    let n = 0;
    for (const f of fs.readdirSync(this.dir)) {
      const key = f.replace(/\.(webp|json|bin)$/, "");
      if (!this.used.has(key)) { fs.rmSync(path.join(this.dir, f), { force: true }); n++; }
    }
    return n;
  }
}
