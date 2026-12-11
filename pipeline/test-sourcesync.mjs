// Free self-test of the source bucket sync (#142): SigV4 against AWS's published examples, then
// resync, verify, pull, push and prune against a local mock S3 server that checks every
// request's signature. No network, no keys.
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import http from "node:http";
import crypto from "node:crypto";
import { authorization, presignGet, S3Client, EMPTY_SHA256, uriEncode } from "./s3.mjs";
import * as ss from "./sourcesync.mjs";

// --- SigV4: AWS examples -------------------------------------------------------------------
{
  // aws-sig-v4-test-suite "get-vanilla"
  const auth = authorization({
    method: "GET", path: "/", headers: { host: "example.amazonaws.com", "x-amz-date": "20150830T123600Z" },
    payloadHash: EMPTY_SHA256, accessKeyId: "AKIDEXAMPLE", secretAccessKey: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
    region: "us-east-1", service: "service",
  });
  assert.equal(auth, "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders=host;x-amz-date, Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31");
  // S3 docs, "Example: GET Object" (header signing)
  const s3auth = authorization({
    method: "GET", path: "/test.txt",
    headers: { host: "examplebucket.s3.amazonaws.com", range: "bytes=0-9", "x-amz-content-sha256": EMPTY_SHA256, "x-amz-date": "20130524T000000Z" },
    payloadHash: EMPTY_SHA256, accessKeyId: "AKIAIOSFODNN7EXAMPLE", secretAccessKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", region: "us-east-1",
  });
  assert.ok(s3auth.endsWith("Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"), s3auth);
  // S3 docs, presigned URL example
  const url = presignGet({
    endpoint: "https://examplebucket.s3.amazonaws.com", host: "examplebucket.s3.amazonaws.com", path: "/test.txt",
    accessKeyId: "AKIAIOSFODNN7EXAMPLE", secretAccessKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", region: "us-east-1",
    date: new Date("2013-05-24T00:00:00Z"), expires: 86400,
  });
  assert.ok(url.endsWith("X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"), url);
  assert.equal(uriEncode("a b/c*"), "a%20b%2Fc%2A");
  console.log("sigv4: AWS examples OK");
}

// --- the layout ----------------------------------------------------------------------------
{
  const c = ss.classify;
  assert.equal(c("centro/x0_y0.webp"), "bucket");
  assert.equal(c("base/b0_1.webp"), "bucket");
  assert.equal(c("centro/history/x1_y0__tile-v3__461-1__a1.webp"), "bucket");
  assert.equal(c("stitched/open-sea/x-3_y4.webp"), "bucket");
  assert.equal(c("stitched/base/b1_2.webp"), "bucket");
  assert.equal(c("depth/centro/x0_y0.webp"), "bucket");
  assert.equal(c("depth/base/b0_1.webp"), "bucket");
  assert.equal(c("stitched-2k/centro/x0_y0.webp"), "bucket");
  assert.equal(c("stitched-2k/base/b0_1.webp"), "bucket");
  assert.equal(c("aux/centro/x0_y0.webp"), "bucket");
  assert.equal(c("aux/base/b0_1.webp"), "bucket");
  assert.equal(c("night/centro/x0_y0.webp"), "bucket");
  assert.equal(c("night/base/b0_1.webp"), "bucket");
  assert.equal(c("fg/centro/x0_y0.webp"), "bucket");
  assert.equal(c("seam-patches/x3_y-5__patch1.webp"), "bucket");
  assert.deepEqual(ss.setsOf("stitched-2k/centro/x0_y0.webp"), ["hires"]);
  assert.deepEqual(ss.setsOf("aux/base/b0_1.webp"), ["aux"]);
  assert.deepEqual(ss.setsOf("night/centro/x0_y0.webp"), ["night"]);
  assert.deepEqual(ss.setsOf("fg/sonhos-boca/x3_y-5.webp"), ["fg"]);
  assert.deepEqual(ss.setsOf("seam-patches/x3_y-5.webp"), ["seam_patches"]);
  assert.equal(c("fg/base/b0_0.webp"), "refused");
  assert.equal(c("stitched/phase2-seams.jpg"), "bucket");
  assert.equal(c("phase2-preview.jpg"), "bucket");
  assert.equal(c("qa/centro.jpg"), "bucket");
  assert.equal(c("qa/audit/x-1_y2.jpg"), "git");
  assert.equal(c("qa/photo-audit/x3_y-2.jpg"), "git");
  for (const f of ["coverage.json", "ledger.jsonl", "runs/1-1.json", "runs/depth-1-1.json", "COVERAGE.md", "stitched/index.json", "base/index.json", "depth/index.json", "qa/README.md", "qa/sheets.json", "qa/photo-audit.json", "qa/photo-audit.md", "qa/audit.json", "atlas.gpkg"]) assert.equal(c(f), "git", f);
  // what a raw render would look like: refused, never uploaded
  for (const f of ["centro/x0_y0.jpg", "work/x0_y0.jpg", "centro/x0_y0.png", "stitched/centro/x0_y0.jpg"]) assert.equal(c(f), "refused", f);
  assert.deepEqual(ss.parseSets("all"), Object.keys(ss.SETS));
  assert.deepEqual(ss.parseSets("frames, stitched"), ["frames", "stitched"]);
  assert.throws(() => ss.parseSets("raw"));
  console.log("layout: OK");
}

// --- mock S3 (path style, signature checked on every request) -------------------------------
const CREDS = { accessKeyId: "AKIDTEST", secretAccessKey: "secret/test+key" };
const BUCKET = "itaverso-source";
const store = new Map(); // key -> { body, meta, etag }
let failNext = 0, requests = 0, pageSize = 3;
const server = http.createServer(async (req, res) => {
  requests++;
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const body = Buffer.concat(chunks);
  const u = new URL(req.url, "http://x");
  const query = Object.fromEntries(u.searchParams);
  const signedNames = /SignedHeaders=([^,]+)/.exec(req.headers.authorization || "")?.[1].split(";") ?? [];
  const headers = Object.fromEntries(signedNames.map((n) => [n, req.headers[n]]));
  const want = authorization({ method: req.method, path: u.pathname, query, headers, payloadHash: req.headers["x-amz-content-sha256"], region: "auto", ...CREDS });
  const bodyHash = crypto.createHash("sha256").update(body).digest("hex");
  if (req.headers.authorization !== want || !signedNames.includes("host") || bodyHash !== req.headers["x-amz-content-sha256"]) {
    res.writeHead(403); return res.end("<Error><Code>SignatureDoesNotMatch</Code></Error>");
  }
  if (failNext > 0) { failNext--; res.writeHead(500); return res.end("<Error><Code>InternalError</Code></Error>"); }
  const prefix = `/${BUCKET}`;
  assert.ok(u.pathname.startsWith(prefix));
  const key = decodeURIComponent(u.pathname.slice(prefix.length + 1));
  if (req.method === "GET" && !key) {
    const all = [...store.keys()].filter((k) => k.startsWith(query.prefix || "")).sort();
    const start = query["continuation-token"] ? Number(query["continuation-token"]) : 0;
    const page = all.slice(start, start + pageSize);
    const more = start + pageSize < all.length;
    res.writeHead(200, { "content-type": "application/xml" });
    return res.end(`<?xml version="1.0"?><ListBucketResult><IsTruncated>${more}</IsTruncated>${more ? `<NextContinuationToken>${start + pageSize}</NextContinuationToken>` : ""}${page.map((k) => `<Contents><Key>${k}</Key><Size>${store.get(k).body.length}</Size><ETag>&quot;${store.get(k).etag}&quot;</ETag></Contents>`).join("")}</ListBucketResult>`);
  }
  const o = store.get(key);
  if (req.method === "PUT") {
    const meta = Object.fromEntries(Object.entries(req.headers).filter(([k]) => k.startsWith("x-amz-meta-")));
    const etag = crypto.createHash("md5").update(body).digest("hex");
    store.set(key, { body, meta, etag });
    res.writeHead(200, { etag: `"${etag}"` }); return res.end();
  }
  if (req.method === "DELETE") { store.delete(key); res.writeHead(204); return res.end(); }
  if (!o) { res.writeHead(404); return res.end("<Error><Code>NoSuchKey</Code></Error>"); }
  res.writeHead(200, { etag: `"${o.etag}"`, "content-length": o.body.length, ...o.meta });
  return res.end(req.method === "HEAD" ? undefined : o.body);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const endpoint = `http://127.0.0.1:${server.address().port}`;
const client = new S3Client({ endpoint, bucket: BUCKET, ...CREDS });
const quiet = () => {};

try {
  // client basics, with one retried 500
  failNext = 1;
  assert.equal(await client.put("t/a.webp", Buffer.from("abc")), crypto.createHash("md5").update("abc").digest("hex"));
  assert.equal((await client.get("t/a.webp")).toString(), "abc");
  assert.equal(await client.get("t/none.webp"), null);
  assert.equal((await client.head("t/a.webp")).size, 3);
  await client.del("t/a.webp");
  assert.equal(await client.head("t/a.webp"), null);
  // a body cut mid-download ("terminated") is read again; with no tries left it fails
  let cuts = 0;
  const cut = (n) => async () => ({ status: 200, arrayBuffer: async () => { if (cuts++ < n) throw new TypeError("terminated"); return new Uint8Array([7]).buffer; } });
  assert.deepEqual(await new S3Client({ endpoint, bucket: BUCKET, ...CREDS, retries: 1, fetchImpl: cut(1) }).get("k"), Buffer.from([7]));
  assert.equal(cuts, 2);
  cuts = 0;
  await assert.rejects(new S3Client({ endpoint, bucket: BUCKET, ...CREDS, retries: 1, fetchImpl: cut(9) }).get("k"), /body TypeError/);
  const bad = new S3Client({ endpoint, bucket: BUCKET, accessKeyId: CREDS.accessKeyId, secretAccessKey: "wrong" });
  await assert.rejects(bad.get("t/a.webp"), /HTTP 403 SignatureDoesNotMatch/);
  console.log("s3 client: OK (signatures checked by the mock, a 500 retried)");

  // a tiles branch checkout with images (as on the branch today) and the metadata
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "sourcesync-"));
  const full = path.join(tmp, "full"), T = path.join(full, "tiles");
  const put = (root, rel, data) => { fs.mkdirSync(path.dirname(path.join(root, rel)), { recursive: true }); fs.writeFileSync(path.join(root, rel), data); };
  const files = {
    "centro/x0_y0.webp": "f00", "centro/x1_y0.webp": "f10", "base/b0_0.webp": "b00",
    "centro/history/x1_y0__tile-v1__1-1.webp": "h10",
    "stitched/centro/x0_y0.webp": "s00", "stitched/centro/x1_y0.webp": "s10", "stitched/base/b0_0.webp": "sb00",
    "centro/preview.jpg": "pv", "phase2-preview.jpg": "p2", "stitched/phase2-seams.jpg": "seams", "qa/centro.jpg": "sheet",
    "qa/audit/x0_y0.jpg": "crop", "qa/photo-audit/x1_y0.jpg": "pcrop",
    "coverage.json": "{}\n", "ledger.jsonl": "", "COVERAGE.md": "# c\n", "stitched/index.json": "{}\n", "qa/README.md": "# qa\n", "runs/1-1.json": "{}\n",
  };
  for (const [k, v] of Object.entries(files)) put(T, k, v);
  // the bucket already holds an old copy of some of them, and a file deleted since
  await client.put("tiles/centro/x0_y0.webp", Buffer.from("f00"));
  await client.put("tiles/centro/x1_y0.webp", Buffer.from("old"));
  await client.put("tiles/centro/x9_y9.webp", Buffer.from("gone"));
  await client.put("tiles/qa/audit/x0_y0.jpg", Buffer.from("crop"));

  // resync: uploads only what differs, writes objects.json, verifies; orphans are reported
  let r = await ss.resync({ from: full, client, log: quiet });
  assert.equal(r.ok, true);
  assert.equal(r.uploaded, 10); // 11 bucket images, x0_y0 already there
  assert.equal(r.count, 11);
  assert.deepEqual(r.orphans.sort(), ["centro/x9_y9.webp", "qa/audit/x0_y0.jpg"]);
  const man = ss.readManifest(T);
  assert.equal(man.count, 11);
  assert.equal(man.bytes, Object.keys(man.objects).reduce((s, k) => s + man.objects[k].size, 0));
  assert.ok(!man.objects["qa/audit/x0_y0.jpg"] && !man.objects["coverage.json"]);
  assert.equal(store.get("tiles/centro/x1_y0.webp").meta["x-amz-meta-sha256"], ss.hashes(Buffer.from("f10")).sha256);
  // a second resync uploads nothing; prune removes the orphans
  r = await ss.resync({ from: full, client, prune: true, log: quiet });
  assert.equal(r.uploaded, 0);
  assert.ok(!store.has("tiles/centro/x9_y9.webp") && !store.has("tiles/qa/audit/x0_y0.jpg"));
  assert.equal((await ss.verify({ dir: full, client, log: quiet })).orphans.length, 0);
  console.log("resync + verify + prune: OK");

  // the metadata-only checkout the workflows use (sparse: no images but the QA crops)
  const git = path.join(tmp, "git");
  for (const rel of ss.walk(T)) if (ss.classify(rel) === "git") put(path.join(git, "tiles"), rel, fs.readFileSync(path.join(T, rel)));
  assert.ok(fs.existsSync(path.join(git, "tiles", "objects.json")) && !fs.existsSync(path.join(git, "tiles", "centro/x0_y0.webp")));

  // pull frames only: metadata copied, 3 frames downloaded, nothing else
  const dir = path.join(tmp, "work");
  let p = await ss.pull({ gitDir: git, dir, sets: ["frames"], client, log: quiet });
  assert.deepEqual([p.listed, p.downloaded], [3, 3]);
  assert.equal(fs.readFileSync(path.join(dir, "tiles/centro/x1_y0.webp"), "utf8"), "f10");
  assert.ok(fs.existsSync(path.join(dir, "tiles/qa/audit/x0_y0.jpg")) && fs.existsSync(path.join(dir, "tiles/coverage.json")));
  assert.ok(!fs.existsSync(path.join(dir, "tiles/stitched/centro/x0_y0.webp")));
  // incremental: a second pull downloads nothing; a changed local file is fetched again
  const n0 = requests;
  p = await ss.pull({ gitDir: git, dir, sets: ["frames"], client, log: quiet });
  assert.equal(p.downloaded, 0);
  assert.equal(requests, n0);
  fs.writeFileSync(path.join(dir, "tiles/centro/x0_y0.webp"), "corrupt");
  p = await ss.pull({ gitDir: git, dir, sets: ["frames", "stitched"], client, log: quiet });
  assert.deepEqual([p.listed, p.downloaded], [6, 4]);
  assert.equal(fs.readFileSync(path.join(dir, "tiles/centro/x0_y0.webp"), "utf8"), "f00");
  assert.equal(ss.key({ dir, sets: ["frames"] }), ss.key({ dir: git, sets: ["frames"] }));
  const keyBefore = ss.key({ dir, sets: ["frames", "stitched"] });
  const sheetKey = ss.key({ dir, sets: ["sheets"] });
  console.log("pull: OK (only the asked sets, incremental by SHA-256)");

  // push refuses an image outside the layout (a raw render) before uploading anything
  const puts0 = [...store.keys()].length;
  put(path.join(dir, "tiles"), "centro/x5_y5.jpg", "raw");
  put(path.join(dir, "tiles"), "centro/x2_y0.webp", "f20");
  await assert.rejects(ss.push({ gitDir: git, dir, client, log: quiet }), /outside the source layout.*centro\/x5_y5\.jpg/);
  assert.equal([...store.keys()].length, puts0);
  assert.ok(!store.has("tiles/centro/x2_y0.webp"));
  fs.rmSync(path.join(dir, "tiles/centro/x5_y5.jpg"));

  // a run: a new frame, a changed stitched core, a pulled frame moved to history, new metadata,
  // an atlas deleted, a new QA crop
  fs.mkdirSync(path.join(dir, "tiles/centro/history"), { recursive: true });
  fs.renameSync(path.join(dir, "tiles/centro/x1_y0.webp"), path.join(dir, "tiles/centro/history/x1_y0__tile-v2__2-1.webp"));
  fs.writeFileSync(path.join(dir, "tiles/stitched/centro/x0_y0.webp"), "s00-v2");
  fs.writeFileSync(path.join(dir, "tiles/coverage.json"), '{"v":2}\n');
  put(path.join(dir, "tiles"), "runs/2-1.json", "{}\n");
  put(path.join(dir, "tiles"), "qa/photo-audit/x2_y0.jpg", "pcrop2");
  fs.rmSync(path.join(dir, "tiles/COVERAGE.md"));
  r = await ss.push({ gitDir: git, dir, client, log: quiet });
  assert.equal(r.uploaded, 3); // x2_y0, the history copy, the stitched core
  assert.equal(r.removed, 1); // centro/x1_y0.webp (frames were pulled and it is gone)
  assert.equal(store.get("tiles/stitched/centro/x0_y0.webp").body.toString(), "s00-v2");
  const m2 = ss.readManifest(path.join(git, "tiles"));
  assert.equal(m2.count, 12);
  assert.ok(m2.objects["centro/x2_y0.webp"] && m2.objects["centro/history/x1_y0__tile-v2__2-1.webp"] && !m2.objects["centro/x1_y0.webp"]);
  // images of sets this job did not pull stay listed (previews, sheets, history it never had)
  assert.ok(m2.objects["qa/centro.jpg"] && m2.objects["centro/history/x1_y0__tile-v1__1-1.webp"] && m2.objects["phase2-preview.jpg"]);
  // metadata mirrored to the checkout: images never
  assert.equal(fs.readFileSync(path.join(git, "tiles/coverage.json"), "utf8"), '{"v":2}\n');
  assert.ok(fs.existsSync(path.join(git, "tiles/runs/2-1.json")) && fs.existsSync(path.join(git, "tiles/qa/photo-audit/x2_y0.jpg")));
  assert.ok(!fs.existsSync(path.join(git, "tiles/COVERAGE.md")));
  assert.ok(!ss.walk(path.join(git, "tiles")).some((f) => ss.classify(f) === "bucket"));
  assert.notEqual(ss.key({ dir: git, sets: ["frames", "stitched"] }), keyBefore);
  assert.equal(ss.key({ dir: git, sets: ["sheets"] }), sheetKey);
  assert.equal((await ss.verify({ dir: git, client, log: quiet })).ok, true);
  // a push with nothing new uploads nothing and leaves objects.json byte for byte
  const before = fs.readFileSync(path.join(git, "tiles/objects.json"));
  r = await ss.push({ gitDir: git, dir, client, log: quiet });
  assert.equal(r.uploaded, 0);
  assert.ok(before.equals(fs.readFileSync(path.join(git, "tiles/objects.json"))));
  // ... even without credentials
  r = await ss.push({ gitDir: git, dir, client: null, log: quiet });
  assert.equal(r.uploaded, 0);
  console.log("push: OK (raw renders refused, changes uploaded before the metadata, removals scoped to the pulled sets)");

  // a fresh runner pulls the new state; a bucket copy newer than the metadata is used, with a warning
  const dir2 = path.join(tmp, "work2");
  await client.put("tiles/centro/x2_y0.webp", Buffer.from("f20-newer"));
  const logged = [];
  const origLog = console.log;
  console.log = (m) => logged.push(String(m));
  try { p = await ss.pull({ gitDir: git, dir: dir2, sets: ["all"].flatMap(ss.parseSets), client, log: quiet }); } finally { console.log = origLog; }
  assert.equal(p.listed, 12);
  assert.equal(p.mismatched, 1);
  assert.ok(logged.some((l) => l.includes("::warning::centro/x2_y0.webp")));
  assert.equal(fs.readFileSync(path.join(dir2, "tiles/centro/x2_y0.webp"), "utf8"), "f20-newer");
  // the next push records it
  r = await ss.push({ gitDir: git, dir: dir2, client, log: quiet });
  assert.equal(r.uploaded, 1);
  assert.equal(ss.readManifest(path.join(git, "tiles")).objects["centro/x2_y0.webp"].sha256, ss.hashes(Buffer.from("f20-newer")).sha256);
  // a missing object fails the pull loudly; so does a missing objects.json
  store.delete("tiles/qa/centro.jpg");
  await assert.rejects(ss.pull({ gitDir: git, dir: path.join(tmp, "work3"), sets: ["sheets"], client, log: quiet }), /has no tiles\/qa\/centro\.jpg/);
  assert.equal((await ss.verify({ dir: git, client, log: quiet })).ok, false);
  fs.rmSync(path.join(git, "tiles/objects.json"));
  await assert.rejects(ss.pull({ gitDir: git, dir: path.join(tmp, "work4"), sets: ["frames"], client, log: quiet }), /Source bucket re-sync/);
  // pruneHistory: dry-run, keepFlagged=true, keepFlagged=false (--all)
  const pTmp = fs.mkdtempSync(path.join(os.tmpdir(), "sourcesync-prune-"));
  const pGit = path.join(pTmp, "git"), pWork = path.join(pTmp, "work");
  const pObjs = {};
  const addObj = async (rel, content) => {
    const buf = Buffer.from(content);
    await client.put(ss.PREFIX + rel, buf, { contentType: "image/webp", meta: { sha256: ss.hashes(buf).sha256 } });
    pObjs[rel] = ss.hashes(buf);
  };
  await addObj("centro/x0_y0.webp", "cur0");
  await addObj("centro/history/x0_y0__tile-v1__1-1.webp", "old-done-0");
  await addObj("centro/history/x1_y0__tile-v1__1-1.webp", "old-flagged-1");
  await addObj("centro/history/x2_y0__tile-v2__2-1.webp", "old-pending-2");
  put(path.join(pGit, "tiles"), "coverage.json", JSON.stringify({
    cells: {
      x0_y0: { status: "done" },
      x1_y0: { status: "flagged" },
      x2_y0: { status: "pending" },
    },
  }) + "\n");
  ss.writeManifest(path.join(pGit, "tiles"), pObjs);
  const dry = await ss.pruneHistory({ gitDir: pGit, dir: pWork, client, dryRun: true, keepFlagged: true, log: quiet });
  assert.equal(dry.dryRun, true);
  assert.equal(dry.pruned, 1);
  assert.deepEqual(dry.keys, ["centro/history/x0_y0__tile-v1__1-1.webp"]);
  assert.ok(store.has("tiles/centro/history/x0_y0__tile-v1__1-1.webp"));
  assert.equal(ss.readManifest(path.join(pGit, "tiles")).count, 4);

  const pr1 = await ss.pruneHistory({ gitDir: pGit, dir: pWork, client, dryRun: false, keepFlagged: true, log: quiet });
  assert.equal(pr1.pruned, 1);
  assert.equal(pr1.kept, 2);
  assert.ok(!store.has("tiles/centro/history/x0_y0__tile-v1__1-1.webp"));
  assert.ok(store.has("tiles/centro/history/x1_y0__tile-v1__1-1.webp"));
  assert.ok(store.has("tiles/centro/history/x2_y0__tile-v2__2-1.webp"));
  const manAfter1 = ss.readManifest(path.join(pGit, "tiles"));
  assert.equal(manAfter1.count, 3);
  assert.ok(!manAfter1.objects["centro/history/x0_y0__tile-v1__1-1.webp"]);
  assert.ok(manAfter1.objects["centro/history/x1_y0__tile-v1__1-1.webp"]);
  assert.equal((await ss.verify({ dir: pGit, client, log: quiet })).ok, true);

  const prAll = await ss.pruneHistory({ gitDir: pGit, dir: pWork, client, dryRun: false, keepFlagged: false, log: quiet });
  assert.equal(prAll.pruned, 2);
  assert.equal(prAll.kept, 0);
  assert.ok(!store.has("tiles/centro/history/x1_y0__tile-v1__1-1.webp"));
  assert.ok(!store.has("tiles/centro/history/x2_y0__tile-v2__2-1.webp"));
  assert.ok(store.has("tiles/centro/x0_y0.webp"));
  assert.equal(ss.readManifest(path.join(pGit, "tiles")).count, 1);
  assert.equal((await ss.verify({ dir: pGit, client, log: quiet })).ok, true);
  fs.rmSync(pTmp, { recursive: true, force: true });
  console.log("pruneHistory: OK (dry-run, keepFlagged, --all)");

  // the presigned URL works against the mock's key layout
  assert.match(client.presign("tiles/qa/centro.jpg"), new RegExp(`^${endpoint}/${BUCKET}/tiles/qa/centro\\.jpg\\?X-Amz-Algorithm=`));
  fs.rmSync(tmp, { recursive: true, force: true });
  console.log("source bucket sync: all OK");
} finally {
  server.close();
}
