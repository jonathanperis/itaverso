// Pipeline images in the private R2 bucket (#142). Free: R2 has no egress fees, and the
// operations stay far inside the free tier.
//
// The `tiles` branch keeps the small, diffable metadata (coverage.json, ledger.jsonl, runs/,
// COVERAGE.md, stitched/index.json, base/index.json, qa/README.md, qa/sheets.json, the audit
// reports, the atlas, and the small QA crops qa/audit/*.jpg and qa/photo-audit/*.jpg that the
// reports link). Every other image lives in the source bucket under `tiles/`, with the same
// layout as the branch had (tiles/<area>/x*_y*.webp, <area>/history/, stitched/, base/,
// qa/<area>.jpg contact sheets, previews). tiles/objects.json, committed with the metadata,
// lists each of them with its size, SHA-256 and MD5: pulls download only what a job asks for and
// what differs from the local copy, and pushes upload only what changed.
//
// Only stylized output goes to the bucket. Raw Google renders live in $WORK_DIR, never under
// TILES_DIR/tiles, and an image there that is not in the layout below is refused (nothing is
// uploaded). See docs/source-bucket.md.
//
//   node sourcesync.mjs pull --git <checkout> --dir <TILES_DIR> --only <sets>
//       copy the metadata of the tiles branch checkout to TILES_DIR, then download the images
//       of <sets> (comma separated: frames, history, stitched, previews, sheets, all) whose
//       local copy is missing or differs from objects.json
//   node sourcesync.mjs push --git <checkout> --dir <TILES_DIR>
//       upload the images that are new or changed, update objects.json (images of the pulled
//       sets that are gone locally leave it), then copy the metadata back to the checkout (to
//       commit after this command succeeds)
//   node sourcesync.mjs key --dir <dir> --only <sets>
//       a hash of the objects.json entries of <sets> (for cache keys)
//   node sourcesync.mjs resync --from <full checkout> [--prune]
//       one shot (workflow "Source bucket re-sync"): upload every image of a full checkout of
//       the tiles branch whose bucket copy differs (size or MD5 ETag), write objects.json, then
//       verify the bucket against it; --prune deletes objects under tiles/ it does not list
//   node sourcesync.mjs verify --dir <dir> [--prune]
//       check that every object listed in objects.json is in the bucket with its size and MD5,
//       and that the counts and bytes add up
//   node sourcesync.mjs presign <path under tiles/> [--expires <s>]
//       a presigned GET URL, e.g. to open a contact sheet: presign qa/centro.jpg
//   node sourcesync.mjs prune-history --git <checkout> --dir <TILES_DIR> [--dry-run] [--all]
//       delete history/ objects for cells with status === "done" (or all history with --all),
//       update objects.json, and sync metadata back to the checkout
//
// Env: R2_ACCOUNT_ID (or R2_SOURCE_ENDPOINT), R2_SOURCE_BUCKET, R2_SOURCE_ACCESS_KEY_ID,
// R2_SOURCE_SECRET_ACCESS_KEY. SOURCE_SYNC_CONCURRENCY (default 16).
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import { clientFromEnv } from "./s3.mjs";

export const PREFIX = "tiles/";
export const MANIFEST = "objects.json";
const STATE = ".sourcesync.json"; // next to TILES_DIR/tiles, never committed

const A = "[a-z0-9-]+", CELL = "x-?[0-9]+_y-?[0-9]+", BASE = "b[0-9]+_[0-9]+";
/** The image sets a job can pull; together they are the whole bucket layout. */
export const SETS = {
  frames: new RegExp(`^(?!seam-patches/)(${A}/${CELL}|base/${BASE})\\.webp$`),
  history: new RegExp(`^${A}/history/[A-Za-z0-9_.-]+\\.webp$`),
  stitched: new RegExp(`^stitched/(${A}/${CELL}|base/${BASE})\\.webp$`),
  hires: new RegExp(`^stitched-2k/(${A}/${CELL}|base/${BASE})\\.webp$`),
  depth: new RegExp(`^depth/(${A}/${CELL}|base/${BASE})\\.webp$`),
  aux: new RegExp(`^aux/(${A}/${CELL}|base/${BASE})\\.webp$`),
  night: new RegExp(`^night/(${A}/${CELL}|base/${BASE})\\.webp$`),
  fg: new RegExp(`^fg/${A}/${CELL}\\.webp$`),
  seam_patches: new RegExp(`^seam-patches/[A-Za-z0-9_.-]+\\.webp$`),
  previews: new RegExp(`^(${A}/preview|phase2-preview|stitched/phase2-seams)\\.jpg$`),
  sheets: new RegExp(`^qa/${A}\\.jpg$`),
};
/** Small QA crops of our stylized cores and OSM, linked from qa/audit.md and qa/photo-audit.md: kept in git. */
export const CROPS = new RegExp(`^qa/(audit|photo-audit)/${CELL}\\.jpg$`);
const IMAGE = /\.(webp|jpe?g|png|gif|avif|tiff?|bmp)$/i;

export const setsOf = (rel) => Object.keys(SETS).filter((k) => SETS[k].test(rel));
/** "bucket" (an image of the layout), "git" (metadata or a QA crop) or "refused" (any other image). */
export function classify(rel) {
  if (CROPS.test(rel)) return "git";
  if (setsOf(rel).length) return "bucket";
  return IMAGE.test(rel) ? "refused" : "git";
}

export function parseSets(s) {
  const list = String(s || "").split(/[\s,]+/).filter(Boolean);
  if (list.includes("all")) return Object.keys(SETS);
  if (list.includes("none")) return [];
  for (const k of list) if (!SETS[k]) throw new Error(`unknown image set "${k}" (use ${Object.keys(SETS).join(", ")}, all or none)`);
  return [...new Set(list)];
}
const inSets = (rel, sets) => sets.some((k) => SETS[k].test(rel));

/** Relative paths (with /) of every file under root, skipping .git. */
export function walk(root) {
  const out = [];
  const rec = (d, rel) => {
    let ents;
    try { ents = fs.readdirSync(d, { withFileTypes: true }); } catch { return; }
    for (const e of ents) {
      if (e.name === ".git") continue;
      const r = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) rec(path.join(d, e.name), r);
      else if (e.isFile()) out.push(r);
    }
  };
  rec(root, "");
  return out.sort();
}

export const hashes = (buf) => ({
  size: buf.length,
  sha256: crypto.createHash("sha256").update(buf).digest("hex"),
  md5: crypto.createHash("md5").update(buf).digest("hex"),
});
const contentType = (rel) => (rel.endsWith(".webp") ? "image/webp" : "image/jpeg");

export function readManifest(tilesDir, { required = true } = {}) {
  const f = path.join(tilesDir, MANIFEST);
  if (!fs.existsSync(f)) {
    if (!required) return { version: 1, bucket_prefix: PREFIX, objects: {} };
    throw new Error(`no tiles/${MANIFEST} in ${tilesDir}: the source bucket has not been synced yet (run the "Source bucket re-sync" workflow once, docs/source-bucket.md)`);
  }
  const m = JSON.parse(fs.readFileSync(f, "utf8"));
  if (m.version !== 1 || !m.objects) throw new Error(`tiles/${MANIFEST}: unknown format`);
  return m;
}

/** objects.json, one object per line (sorted), so its diffs stay small and readable. */
export function writeManifest(tilesDir, objects) {
  const keys = Object.keys(objects).sort();
  const bytes = keys.reduce((s, k) => s + objects[k].size, 0);
  const lines = keys.map((k) => `  ${JSON.stringify(k)}: ${JSON.stringify({ size: objects[k].size, sha256: objects[k].sha256, md5: objects[k].md5 })}`);
  const head = [
    "{",
    ` "version": 1,`,
    ` "about": "Images of the pipeline working set in the private R2 source bucket (#142, docs/source-bucket.md); key = bucket key without the tiles/ prefix",`,
    ` "bucket_prefix": ${JSON.stringify(PREFIX)},`,
    ` "count": ${keys.length},`,
    ` "bytes": ${bytes},`,
  ];
  const body = keys.length ? [` "objects": {`, lines.map((l) => ` ${l}`).join(",\n"), " }"] : [` "objects": {}`];
  const text = [...head, ...body, "}", ""].join("\n");
  const f = path.join(tilesDir, MANIFEST);
  const old = fs.existsSync(f) ? fs.readFileSync(f, "utf8") : null;
  if (old !== text) fs.writeFileSync(f, text);
  return { count: keys.length, bytes, changed: old !== text };
}

/** Runs fn over items with at most n in flight; rejects on the first error after all settle. */
export async function pool(items, n, fn) {
  let i = 0, err = null;
  const worker = async () => {
    while (i < items.length) {
      const k = i++;
      try { await fn(items[k], k); } catch (e) { err ??= e; }
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, Math.min(n, items.length)) }, worker));
  if (err) throw err;
}

const concurrency = () => Math.max(1, Number(process.env.SOURCE_SYNC_CONCURRENCY) || 16);
const mb = (b) => `${(b / 1048576).toFixed(1)} MB`;
const summary = (lines) => { if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join("\n") + "\n\n"); };

/** Mirrors the metadata (everything classified "git") of fromTiles into toTiles; images are left alone. */
export function syncMetadata(fromTiles, toTiles) {
  const from = walk(fromTiles).filter((r) => classify(r) === "git");
  const have = new Set(from);
  let copied = 0, removed = 0;
  for (const r of from) {
    const src = path.join(fromTiles, r), dst = path.join(toTiles, r);
    const a = fs.readFileSync(src);
    if (fs.existsSync(dst) && fs.readFileSync(dst).equals(a)) continue;
    fs.mkdirSync(path.dirname(dst), { recursive: true });
    fs.writeFileSync(dst, a);
    copied++;
  }
  for (const r of walk(toTiles)) {
    if (classify(r) !== "git" || have.has(r)) continue;
    fs.rmSync(path.join(toTiles, r));
    removed++;
  }
  return { copied, removed };
}

/** Pull: metadata from the checkout, then the images of `sets` that are missing or differ locally. */
export async function pull({ gitDir, dir, sets, client, log = console.log }) {
  const T = path.join(dir, "tiles");
  fs.mkdirSync(T, { recursive: true });
  if (gitDir && path.resolve(gitDir) !== path.resolve(dir)) {
    const m = syncMetadata(path.join(gitDir, "tiles"), T);
    log(`metadata: ${m.copied} files copied from the tiles branch, ${m.removed} removed`);
  }
  const man = readManifest(T);
  const want = Object.keys(man.objects).filter((k) => inSets(k, sets));
  const wantSet = new Set(want);
  // a stale local image of these sets that objects.json no longer lists would come back on push
  let stale = 0;
  for (const r of walk(T)) if (classify(r) === "bucket" && inSets(r, sets) && !wantSet.has(r)) { fs.rmSync(path.join(T, r)); stale++; }
  const todo = [];
  for (const k of want) {
    const f = path.join(T, k), e = man.objects[k];
    if (fs.existsSync(f) && fs.statSync(f).size === e.size && hashes(fs.readFileSync(f)).sha256 === e.sha256) continue;
    todo.push(k);
  }
  let bytes = 0, mismatched = 0;
  if (todo.length && !client) throw new Error("source bucket not configured");
  await pool(todo, concurrency(), async (k) => {
    const buf = await client.get(PREFIX + k);
    if (!buf) throw new Error(`tiles/${MANIFEST} lists ${k}, but the source bucket has no ${PREFIX}${k}`);
    const h = hashes(buf);
    if (h.sha256 !== man.objects[k].sha256) {
      // the bucket copy is newer than the metadata (a run uploaded it, then its commit did not land)
      mismatched++;
      console.log(`::warning::${k}: the bucket copy differs from tiles/${MANIFEST} (a later upload whose metadata commit did not land); using the bucket copy`);
    }
    fs.mkdirSync(path.dirname(path.join(T, k)), { recursive: true });
    fs.writeFileSync(path.join(T, k), buf);
    bytes += buf.length;
  });
  fs.writeFileSync(path.join(dir, STATE), JSON.stringify({ sets, at: new Date().toISOString() }) + "\n");
  log(`images [${sets.join(", ") || "none"}]: ${want.length} listed, ${todo.length} downloaded (${mb(bytes)}), ${want.length - todo.length} already local${stale ? `, ${stale} stale local files removed` : ""}${mismatched ? `, ${mismatched} newer than the metadata` : ""}`);
  return { listed: want.length, downloaded: todo.length, bytes, stale, mismatched };
}

/**
 * Push: upload new or changed images, update objects.json, then copy the metadata back to the
 * checkout. Images of the pulled sets that are no longer there leave objects.json (their bucket
 * objects stay until a re-sync with --prune); images of sets this job never pulled are kept.
 */
export async function push({ gitDir, dir, client, log = console.log }) {
  const T = path.join(dir, "tiles");
  const man = readManifest(T);
  let pulled = [];
  try { pulled = JSON.parse(fs.readFileSync(path.join(dir, STATE), "utf8")).sets; } catch { /* nothing pulled: no removals */ }
  const local = walk(T);
  const refused = local.filter((r) => classify(r) === "refused");
  if (refused.length) throw new Error(`refusing to push: images outside the source layout under tiles/: ${refused.slice(0, 10).join(", ")}${refused.length > 10 ? ", ..." : ""}`);
  const objects = { ...man.objects };
  const present = new Set();
  const up = [];
  for (const r of local) {
    if (classify(r) !== "bucket") continue;
    present.add(r);
    const buf = fs.readFileSync(path.join(T, r)), h = hashes(buf);
    if (objects[r]?.sha256 === h.sha256 && objects[r]?.size === h.size) continue;
    up.push({ r, h });
  }
  let bytes = 0;
  if (up.length && !client) throw new Error("source bucket not configured");
  await pool(up, concurrency(), async ({ r, h }) => {
    const etag = await client.put(PREFIX + r, fs.readFileSync(path.join(T, r)), { contentType: contentType(r), meta: { sha256: h.sha256 } });
    if (etag && etag !== h.md5) throw new Error(`upload of ${r}: the bucket ETag does not match the MD5 of the file`);
    objects[r] = h;
    bytes += h.size;
  });
  let removed = 0;
  for (const k of Object.keys(objects)) if (inSets(k, pulled) && !present.has(k)) { delete objects[k]; removed++; }
  const w = writeManifest(T, objects);
  log(`uploaded ${up.length} images (${mb(bytes)}); ${removed} left objects.json; objects.json: ${w.count} objects, ${mb(w.bytes)}${w.changed ? "" : " (unchanged)"}`);
  if (gitDir && path.resolve(gitDir) !== path.resolve(dir)) {
    const m = syncMetadata(T, path.join(gitDir, "tiles"));
    log(`metadata: ${m.copied} files copied to the tiles branch checkout, ${m.removed} removed`);
  }
  summary([`### Source bucket (#142)`, "", `Uploaded ${up.length} images (${mb(bytes)}); objects.json lists ${w.count} (${mb(w.bytes)}).`]);
  return { uploaded: up.length, bytes, removed, count: w.count };
}

/** Hash of the objects.json entries of `sets` (stable; for actions/cache keys). */
export function key({ dir, sets }) {
  const man = readManifest(path.join(dir, "tiles"));
  const h = crypto.createHash("sha256");
  for (const k of Object.keys(man.objects).filter((k) => inSets(k, sets)).sort()) h.update(`${k} ${man.objects[k].sha256}\n`);
  return h.digest("hex");
}

/** Compares the bucket with objects.json: every object present with its size and MD5, counts and bytes equal. */
export async function verify({ dir, client, prune = false, log = console.log }) {
  const man = readManifest(path.join(dir, "tiles"));
  const remote = new Map((await client.list(PREFIX)).map((o) => [o.key.slice(PREFIX.length), o]));
  const keys = Object.keys(man.objects);
  const missing = [], wrong = [];
  let count = 0, bytes = 0;
  for (const k of keys) {
    const e = man.objects[k], o = remote.get(k);
    if (!o) { missing.push(k); continue; }
    let same = o.size === e.size && o.etag === e.md5;
    if (!same && o.size === e.size && o.etag.includes("-")) {
      // multipart ETag (not an MD5): fall back to the SHA-256 the upload recorded
      const hd = await client.head(PREFIX + k);
      same = hd?.meta?.sha256 === e.sha256;
    }
    if (!same) { wrong.push(k); continue; }
    count++; bytes += o.size;
  }
  const listed = new Set(keys);
  const orphans = [...remote.keys()].filter((k) => !listed.has(k));
  const orphanBytes = orphans.reduce((s, k) => s + remote.get(k).size, 0);
  const wantBytes = keys.reduce((s, k) => s + man.objects[k].size, 0);
  const ok = !missing.length && !wrong.length && count === keys.length && bytes === wantBytes
    && count === man.count && bytes === man.bytes;
  log(`verify: objects.json lists ${keys.length} (${wantBytes} B); the bucket has ${count} of them with the right size and MD5 (${bytes} B); ${missing.length} missing, ${wrong.length} different; ${orphans.length} other objects under ${PREFIX} (${orphanBytes} B)`);
  for (const k of [...missing, ...wrong].slice(0, 20)) log(`  bad: ${k}`);
  if (prune && ok && orphans.length) {
    await pool(orphans, concurrency(), (k) => client.del(PREFIX + k));
    log(`pruned ${orphans.length} objects not in objects.json`);
  }
  summary([
    "### Source bucket verification (#142)", "",
    "| | objects | bytes |", "|---|---:|---:|",
    `| objects.json | ${keys.length} | ${wantBytes} |`,
    `| in the bucket, same size and MD5 | ${count} | ${bytes} |`,
    `| missing / different | ${missing.length} / ${wrong.length} | |`,
    `| other objects under ${PREFIX}${prune && ok ? " (pruned)" : ""} | ${orphans.length} | ${orphanBytes} |`,
    "", ok ? "**OK**" : "**MISMATCH**",
  ]);
  return { ok, count, bytes, missing, wrong, orphans };
}

/** One-shot re-sync from a full checkout of the tiles branch (images included). */
export async function resync({ from, client, prune = false, log = console.log }) {
  const T = path.join(from, "tiles");
  const local = walk(T);
  const refused = local.filter((r) => classify(r) === "refused");
  if (refused.length) throw new Error(`images outside the source layout: ${refused.slice(0, 10).join(", ")}`);
  const remote = new Map((await client.list(PREFIX)).map((o) => [o.key.slice(PREFIX.length), o]));
  const objects = {}, up = [];
  let localBytes = 0;
  for (const r of local) {
    if (classify(r) !== "bucket") continue;
    const h = hashes(fs.readFileSync(path.join(T, r)));
    objects[r] = h; localBytes += h.size;
    const o = remote.get(r);
    if (!o || o.size !== h.size || o.etag !== h.md5) up.push(r);
  }
  let bytes = 0;
  await pool(up, concurrency(), async (r) => {
    const h = objects[r];
    const etag = await client.put(PREFIX + r, fs.readFileSync(path.join(T, r)), { contentType: contentType(r), meta: { sha256: h.sha256 } });
    if (etag && etag !== h.md5) throw new Error(`upload of ${r}: the bucket ETag does not match the MD5 of the file`);
    bytes += h.size;
  });
  log(`resync: ${Object.keys(objects).length} images on the branch (${localBytes} B); ${up.length} uploaded (${mb(bytes)}), ${Object.keys(objects).length - up.length} already in the bucket`);
  const w = writeManifest(T, objects);
  if (w.count !== Object.keys(objects).length || w.bytes !== localBytes) throw new Error("objects.json totals do not match the branch");
  return { uploaded: up.length, ...(await verify({ dir: from, client, prune, log })) };
}

/**
 * Prunes history/ objects from the bucket and objects.json when their cell is "done" in
 * coverage.json (preserving flagged/pending cell history unless keepFlagged is false).
 */
export async function pruneHistory({ gitDir, dir, client, dryRun = false, keepFlagged = true, log = console.log }) {
  const workDir = dir || gitDir;
  if (!workDir) throw new Error("pruneHistory: dir or gitDir is required");
  const T = path.join(workDir, "tiles");
  fs.mkdirSync(T, { recursive: true });
  if (gitDir && path.resolve(gitDir) !== path.resolve(workDir) && !fs.existsSync(path.join(T, MANIFEST))) {
    const m = syncMetadata(path.join(gitDir, "tiles"), T);
    log(`metadata: ${m.copied} files copied from the tiles branch, ${m.removed} removed`);
  }
  const man = readManifest(T);
  const covPath = path.join(T, "coverage.json");
  let cov = { cells: {} };
  if (fs.existsSync(covPath)) {
    cov = JSON.parse(fs.readFileSync(covPath, "utf8"));
  } else if (keepFlagged) {
    throw new Error(`no tiles/coverage.json in ${T}`);
  }
  const historyKeys = Object.keys(man.objects).filter((k) => SETS.history.test(k)).sort();
  const prunable = [];
  for (const k of historyKeys) {
    if (!keepFlagged) {
      prunable.push(k);
      continue;
    }
    const m = /^[a-z0-9-]+\/history\/([^/]+?)__/.exec(k);
    const cellId = m?.[1];
    if (cellId && cov.cells?.[cellId]?.status === "done") prunable.push(k);
  }
  const prunedBytes = prunable.reduce((s, k) => s + (man.objects[k]?.size || 0), 0);
  if (dryRun) {
    log(`prune-history (dry-run): ${prunable.length} of ${historyKeys.length} history object(s) would be pruned (${mb(prunedBytes)})`);
    return {
      dryRun: true,
      pruned: prunable.length,
      kept: historyKeys.length - prunable.length,
      bytes: prunedBytes,
      keys: prunable,
      count: Object.keys(man.objects).length,
    };
  }
  const objects = { ...man.objects };
  if (prunable.length) {
    if (!client) throw new Error("source bucket not configured");
    await pool(prunable, concurrency(), (k) => client.del(PREFIX + k));
    for (const k of prunable) {
      delete objects[k];
      const localFile = path.join(T, k);
      if (fs.existsSync(localFile)) fs.rmSync(localFile);
    }
  }
  const w = writeManifest(T, objects);
  if (gitDir && path.resolve(gitDir) !== path.resolve(workDir)) {
    const m = syncMetadata(T, path.join(gitDir, "tiles"));
    log(`metadata: ${m.copied} files copied to the tiles branch checkout, ${m.removed} removed`);
  }
  log(`prune-history: pruned ${prunable.length} of ${historyKeys.length} history object(s) (${mb(prunedBytes)}); objects.json: ${w.count} objects, ${mb(w.bytes)}`);
  return {
    dryRun: false,
    pruned: prunable.length,
    kept: historyKeys.length - prunable.length,
    bytes: prunedBytes,
    keys: prunable,
    count: w.count,
  };
}

function args(argv) {
  const o = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--prune" || a === "--dry-run" || a === "--all") o[a.slice(2)] = true;
    else if (a.startsWith("--")) o[a.slice(2)] = argv[++i];
    else o._.push(a);
  }
  return o;
}

async function main() {
  const o = args(process.argv.slice(2));
  const cmd = o._[0];
  const need = () => clientFromEnv();
  if (cmd === "pull") {
    const sets = parseSets(o.only);
    const dir = o.dir || process.env.TILES_DIR;
    // no client needed when nothing is to be downloaded (e.g. --only none)
    let client = null;
    try { client = need(); } catch (e) { if (sets.length) throw e; }
    await pull({ gitDir: o.git, dir, sets, client });
  } else if (cmd === "push") {
    // without credentials a push that has nothing to upload still copies the metadata back
    let client = null;
    try { client = need(); } catch { /* checked when there is something to upload */ }
    await push({ gitDir: o.git, dir: o.dir || process.env.TILES_DIR, client });
  } else if (cmd === "key") {
    console.log(key({ dir: o.dir, sets: parseSets(o.only) }));
  } else if (cmd === "verify") {
    const r = await verify({ dir: o.dir, client: need(), prune: !!o.prune });
    if (!r.ok) process.exit(1);
  } else if (cmd === "resync") {
    const r = await resync({ from: o.from, client: need(), prune: !!o.prune });
    if (!r.ok) process.exit(1);
  } else if (cmd === "presign") {
    const rel = o._[1];
    if (!rel) throw new Error("usage: presign <path under tiles/>, e.g. qa/centro.jpg");
    console.log(need().presign(PREFIX + rel.replace(/^tiles\//, ""), Number(o.expires) || 3600));
  } else if (cmd === "prune-history") {
    const dryRun = !!o["dry-run"];
    let client = null;
    if (!dryRun) {
      try { client = need(); } catch { /* checked inside pruneHistory if keys are pruned */ }
    }
    await pruneHistory({
      gitDir: o.git,
      dir: o.dir || process.env.TILES_DIR,
      client,
      dryRun,
      keepFlagged: !o.all,
    });
  } else {
    console.error("usage: node sourcesync.mjs pull|push|key|verify|resync|presign|prune-history (see the header of this file)");
    process.exit(2);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((e) => { console.error(`::error::${e.message}`); process.exit(1); });
}
