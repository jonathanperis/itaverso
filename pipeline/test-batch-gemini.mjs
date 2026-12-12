// Free self-test for Gemini Files API + :batchGenerateContent runner (#259).
// Uses a local mock HTTP server; zero network, zero paid API calls.
import assert from "node:assert/strict";
import http from "node:http";
import {
  TIER1_ENQUEUED_TOKEN_CAP,
  chunkBatchRequests,
  buildJsonl,
  buildJsonlBuffer,
  parseBatchJsonl,
  uploadJsonlFile,
  submitBatchJob,
  pollBatchJob,
  downloadBatchResults,
  runBatchChunked,
  resumeBatchJobs,
  maskSecret,
} from "./batch-gemini.mjs";
import { NB3_MODEL, estimateGeminiUsd } from "./gemini-nb3.mjs";

const SECRET_KEY = "AIzaSy-mock-secret-key-do-not-leak";

// --- 1. Masking & JSONL helpers ------------------------------------------------------------
{
  const masked = maskSecret(`error calling ?key=${SECRET_KEY} with ${SECRET_KEY}`, SECRET_KEY);
  assert.ok(!masked.includes(SECRET_KEY), masked);
  assert.equal(masked, "error calling ?key=*** with ***");

  const jsonl = buildJsonl([
    { key: "k1", request: { contents: [{ parts: [{ text: "hello" }] }] } },
    { key: "k2", request: { contents: [{ parts: [{ text: "world" }] }] } },
  ]);
  const lines = jsonl.trim().split("\n").map((l) => JSON.parse(l));
  assert.equal(lines.length, 2);
  assert.equal(lines[0].key, "k1");
  assert.equal(lines[1].request.contents[0].parts[0].text, "world");
  assert.equal(buildJsonl([]), "");
  assert.throws(() => buildJsonl([{ key: "", request: {} }]), /missing string key/);
  assert.throws(() => parseBatchJsonl('{"key":"a"}\n{bad-json'), /Invalid batch JSONL at line 2/);
  console.log("batch-gemini helpers: OK");
}

// --- 2. Tier 1 Chunking (<= 250 requests AND <= 1.5M tokens) -------------------------------
{
  const items560 = Array.from({ length: 560 }, (_, idx) => ({
    key: `tile-${idx}`,
    resolution: "2K",
    request: { contents: [{ parts: [{ text: `draw tile ${idx}` }] }] },
  }));
  const chunks560 = chunkBatchRequests(items560);
  assert.equal(chunks560.length, 3);
  assert.deepEqual(chunks560.map((c) => c.length), [250, 250, 60]);

  // Oversized caller cap still clamped to <= 250 requests / <= 1.5M tokens
  const clamped = chunkBatchRequests(items560, { maxRequests: 1000, maxTokens: 5_000_000 });
  assert.deepEqual(clamped.map((c) => c.length), [250, 250, 60]);

  // Token-cap split: 10 items x 400k tokens = 4M -> max 3 items per chunk (1.2M <= 1.5M)
  const heavy = Array.from({ length: 10 }, (_, idx) => ({
    key: `heavy-${idx}`,
    estimatedTokens: 400_000,
    request: { contents: [{ parts: [{ text: "heavy" }] }] },
  }));
  const heavyChunks = chunkBatchRequests(heavy);
  assert.deepEqual(heavyChunks.map((c) => c.length), [3, 3, 3, 1]);

  // Inline image token estimation prevents exceeding Tier 1 token limit on big image batches
  const bigImgs = Array.from({ length: 400 }, (_, idx) => ({
    key: `img-${idx}`,
    request: {
      contents: [{
        parts: [
          { inline_data: { mime_type: "image/png", data: "AAAA" } },
          { inline_data: { mime_type: "image/png", data: "BBBB" } },
          { text: "x".repeat(4000) },
        ],
      }],
    },
  }));
  const imgChunks = chunkBatchRequests(bigImgs);
  assert.ok(imgChunks.every((c) => c.length <= 250));
  assert.equal(imgChunks.flat().length, 400);

  // Single item exceeding 2M Tier 1 limit is rejected immediately
  assert.throws(
    () => chunkBatchRequests([{ key: "too-big", estimatedTokens: TIER1_ENQUEUED_TOKEN_CAP + 1, request: {} }]),
    /exceeds Tier 1 cap/,
  );
  console.log("chunkBatchRequests (560 -> 3 chunks, 1.5M token cap): OK");
}

// --- 3. Mock Gemini Files API + :batchGenerateContent HTTP server --------------------------
const files = new Map(); // name -> string
const jobs = new Map(); // name -> { polls, failState, outFile, keys }
const events = [];
let nextFileId = 1;
let nextJobId = 1;
let forceMode = null; // null | "fail-job" | "auth-error" | "transient-poll" | "empty-out" | "stream-error" | "dl-500"
const chunkStreamQueues = new Map(); // fileName -> Buffer[]

function extractMultipartJsonl(rawBuf, contentType) {
  const m = /boundary=([^\s;]+)/i.exec(contentType || "");
  assert.ok(m, `missing multipart boundary in ${contentType}`);
  const text = rawBuf.toString("utf8");
  const parts = text.split(`--${m[1]}`);
  const jsonlPart = parts.find((p) => p.includes("Content-Type: application/jsonl"));
  assert.ok(jsonlPart, "missing application/jsonl multipart section");
  const idx = jsonlPart.indexOf("\r\n\r\n");
  assert.ok(idx !== -1);
  return jsonlPart.slice(idx + 4).replace(/\r\n$/, "");
}

const server = http.createServer(async (req, res) => {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  const bodyBuf = Buffer.concat(chunks);
  const u = new URL(req.url, "http://127.0.0.1");

  if (req.headers["x-goog-api-key"] !== SECRET_KEY || forceMode === "auth-error") {
    res.writeHead(403, { "content-type": "application/json" });
    res.end(JSON.stringify({ error: { message: `Invalid key ${SECRET_KEY}` } }));
    return;
  }

  // POST /upload/v1beta/files
  if (req.method === "POST" && u.pathname === "/upload/v1beta/files") {
    const jsonl = extractMultipartJsonl(bodyBuf, req.headers["content-type"]);
    const name = `files/in-${nextFileId++}`;
    files.set(name, jsonl);
    events.push({ type: "upload", name });
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ file: { name, uri: `https://mock.local/${name}`, state: "ACTIVE" } }));
    return;
  }

  // POST /v1beta/models/:batchGenerateContent
  if (req.method === "POST" && u.pathname.endsWith(":batchGenerateContent")) {
    const reqJson = JSON.parse(bodyBuf.toString("utf8"));
    const srcFileName = reqJson.batch?.inputConfig?.fileName;
    assert.ok(srcFileName && files.has(srcFileName), `unknown input file ${srcFileName}`);
    const inputRows = parseBatchJsonl(files.get(srcFileName));
    const jobName = `batches/job-${nextJobId++}`;
    const outFile = `files/out-${jobName.split("/")[1]}`;
    const outLines = forceMode === "empty-out"
      ? ""
      : inputRows.map((r) => JSON.stringify({
        key: r.key,
        response: {
          candidates: [{ finishReason: "STOP", content: { parts: [{ text: `ok:${r.key}:Itanhaém 🌊` }] } }],
          usageMetadata: { promptTokenCount: 200, thoughtsTokenCount: 100, candidatesTokenCount: 1780, totalTokenCount: 2080 },
        },
      })).join("\n") + "\n";
    files.set(outFile, outLines);
    jobs.set(jobName, {
      polls: 0,
      outFile,
      failState: forceMode === "fail-job" ? "JOB_STATE_FAILED" : null,
      transientPoll: forceMode === "transient-poll",
    });
    events.push({ type: "submit", jobName, count: inputRows.length });
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ name: jobName, state: "JOB_STATE_PENDING" }));
    return;
  }

  // GET /v1beta/batches/...
  if (req.method === "GET" && u.pathname.startsWith("/v1beta/batches/")) {
    const jobName = u.pathname.slice("/v1beta/".length);
    const job = jobs.get(jobName);
    if (!job) { res.writeHead(404); res.end("{}"); return; }
    job.polls++;
    if (job.transientPoll && job.polls === 1) {
      res.writeHead(503, { "content-type": "application/json" });
      res.end(JSON.stringify({ error: { message: "temporary unavailable" } }));
      return;
    }
    if (job.failState && job.polls >= 2) {
      events.push({ type: "poll", jobName, state: job.failState });
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ name: jobName, state: job.failState, error: { code: 13, message: `failed for ${SECRET_KEY}` } }));
      return;
    }
    const state = job.polls === 1 ? "JOB_STATE_PENDING" : job.polls === 2 ? "JOB_STATE_RUNNING" : "JOB_STATE_SUCCEEDED";
    events.push({ type: "poll", jobName, state });
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({
      name: jobName,
      state,
      ...(state === "JOB_STATE_SUCCEEDED" ? { dest: { fileName: job.outFile } } : {}),
    }));
    return;
  }

  // GET /download/v1beta/files/...:download
  if (req.method === "GET" && u.pathname.startsWith("/download/v1beta/") && u.pathname.endsWith(":download")) {
    const fileName = u.pathname.slice("/download/v1beta/".length, -":download".length);
    if (forceMode === "dl-500") {
      res.writeHead(500, { "content-type": "application/json" });
      res.end(JSON.stringify({ error: { message: `backend error for ${SECRET_KEY}` } }));
      return;
    }
    if (forceMode === "stream-error") {
      res.writeHead(200, { "content-type": "application/jsonl" });
      res.write('{"key":"partial"}\n{"key":"broken"');
      req.socket?.destroy?.(new Error("forced mid-stream reset"));
      return;
    }
    const presetChunks = chunkStreamQueues.get(fileName);
    if (presetChunks) {
      events.push({ type: "download", fileName });
      res.writeHead(200, { "content-type": "application/jsonl" });
      for (const ch of presetChunks) res.write(ch);
      res.end();
      return;
    }
    const content = files.get(fileName);
    if (content === undefined) { res.writeHead(404); res.end("not found"); return; }
    events.push({ type: "download", fileName });
    res.writeHead(200, { "content-type": "application/jsonl" });
    res.end(content);
    return;
  }

  res.writeHead(404);
  res.end("not found");
});

await new Promise((r) => server.listen(0, "127.0.0.1", r));
const baseUrl = `http://127.0.0.1:${server.address().port}`;
const noSleep = async () => {};

try {
  // Single lifecycle: upload -> submit -> poll (PENDING -> RUNNING -> SUCCEEDED) -> download
  const uploaded = await uploadJsonlFile({
    baseUrl,
    apiKey: SECRET_KEY,
    jsonl: buildJsonl([{ key: "solo-1", request: { contents: [{ parts: [{ text: "test" }] }] } }]),
    displayName: "solo.jsonl",
  });
  assert.equal(uploaded.name, "files/in-1");
  assert.ok(uploaded.uri.endsWith("/files/in-1"));

  const submitted = await submitBatchJob({
    baseUrl,
    apiKey: SECRET_KEY,
    model: NB3_MODEL,
    srcFileName: uploaded.name,
    displayName: "solo-job",
  });
  assert.equal(submitted.name, "batches/job-1");
  assert.equal(submitted.state, "JOB_STATE_PENDING");

  const polled = await pollBatchJob({
    baseUrl,
    apiKey: SECRET_KEY,
    jobName: submitted.name,
    intervalMs: 1,
    timeoutMs: 5000,
    sleepImpl: noSleep,
  });
  assert.equal(polled.state, "JOB_STATE_SUCCEEDED");
  assert.equal(polled.outputFileName, "files/out-job-1");

  const rows = await downloadBatchResults({ baseUrl, apiKey: SECRET_KEY, outputFileName: polled.outputFileName });
  assert.equal(rows.length, 1);
  assert.equal(rows[0].key, "solo-1");
  assert.equal(rows[0].response.candidates[0].content.parts[0].text, "ok:solo-1:Itanhaém 🌊");

  // Streaming download splits raw chunks across multibyte UTF-8 characters without corrupting lines
  const bufPair = buildJsonlBuffer([
    { key: "k1", request: { contents: [{ parts: [{ text: "hello" }] }] } },
    { key: "k2", request: { contents: [{ parts: [{ text: "world" }] }] } },
  ]);
  assert.equal(bufPair.toString("utf8"), buildJsonl([
    { key: "k1", request: { contents: [{ parts: [{ text: "hello" }] }] } },
    { key: "k2", request: { contents: [{ parts: [{ text: "world" }] }] } },
  ]));
  const rawJsonl = Buffer.from(files.get(polled.outputFileName), "utf8");
  const waveIdx = rawJsonl.indexOf(Buffer.from("🌊", "utf8"));
  assert.ok(waveIdx > 0);
  // Cut right inside the 4-byte emoji UTF-8 sequence + across line endings
  chunkStreamQueues.set(polled.outputFileName, [
    rawJsonl.subarray(0, waveIdx + 2),
    rawJsonl.subarray(waveIdx + 2, rawJsonl.length - 1),
    rawJsonl.subarray(rawJsonl.length - 1),
  ]);
  const streamed = [];
  const dlStats = await downloadBatchResults({
    baseUrl,
    apiKey: SECRET_KEY,
    outputFileName: polled.outputFileName,
    onRow: async (row) => streamed.push(row),
  });
  chunkStreamQueues.delete(polled.outputFileName);
  assert.equal(dlStats.rowCount, 1);
  assert.equal(dlStats.downloadedBytes, rawJsonl.length);
  assert.equal(streamed[0].response.candidates[0].content.parts[0].text, "ok:solo-1:Itanhaém 🌊");

  // resumeBatchJobs reuses completed job outputs without re-uploading or resubmitting
  const preResumeEvents = events.length;
  const resumed = await resumeBatchJobs({
    jobNames: [submitted.name],
    baseUrl,
    apiKey: SECRET_KEY,
    resolution: "2K",
    intervalMs: 1,
    sleepImpl: noSleep,
    log: () => {},
  });
  assert.equal(resumed.totals.succeeded, 1);
  assert.equal(resumed.totals.requests, 1);
  assert.ok(resumed.jobs[0].downloadedBytes > 0);
  assert.equal(events.slice(preResumeEvents).filter((e) => e.type === "upload" || e.type === "submit").length, 0);
  console.log("Files API + submit + poll + streaming download + resumeBatchJobs: OK");

  // Full 560-item chunked sequential run (3 chunks: 250 + 250 + 60)
  events.length = 0;
  const items560 = Array.from({ length: 560 }, (_, idx) => ({
    key: `cell-${idx}`,
    resolution: "2K",
    request: { contents: [{ parts: [{ text: `draw ${idx}` }] }] },
  }));
  const run = await runBatchChunked({
    items: items560,
    model: NB3_MODEL,
    baseUrl,
    apiKey: SECRET_KEY,
    displayName: "itaverso-test",
    intervalMs: 1,
    timeoutMs: 5000,
    sleepImpl: noSleep,
    log: () => {},
  });
  assert.equal(run.chunks, 3);
  assert.equal(run.jobs.length, 3);
  assert.equal(run.totals.requests, 560);
  assert.equal(run.totals.succeeded, 560);
  assert.equal(run.totals.failed, 0);
  assert.equal(run.byKey.size, 560);

  // Verify strict sequential ordering: download(chunk k) happens before upload(chunk k+1)
  const chunkOps = events.filter((e) => e.type === "upload" || e.type === "submit" || e.type === "download");
  assert.deepEqual(
    chunkOps.map((e) => e.type),
    ["upload", "submit", "download", "upload", "submit", "download", "upload", "submit", "download"],
  );

  // Verify 50%-off Batch pricing matches estimateGeminiUsd(..., { batch: true })
  const perItemUsd = estimateGeminiUsd(
    { promptTokenCount: 200, thoughtsTokenCount: 100, candidatesTokenCount: 1780, totalTokenCount: 2080 },
    { resolution: "2K", batch: true, imageCount: 1 },
  );
  const fullRateUsd = estimateGeminiUsd(
    { promptTokenCount: 200, thoughtsTokenCount: 100, candidatesTokenCount: 1780, totalTokenCount: 2080 },
    { resolution: "2K", batch: false, imageCount: 1 },
  );
  assert.ok(Math.abs(perItemUsd * 2 - fullRateUsd) < 1e-6, "batch price is 50% of standard");
  assert.ok(Math.abs(run.totals.cost_usd - 560 * perItemUsd) < 1e-4, `got ${run.totals.cost_usd}, want ${560 * perItemUsd}`);
  console.log(`runBatchChunked (560 items -> 3 sequential chunks, 50% batch USD $${run.totals.cost_usd.toFixed(4)}): OK`);

  // Transient 503 during poll recovers cleanly
  forceMode = "transient-poll";
  const subRetry = await submitBatchJob({ baseUrl, apiKey: SECRET_KEY, srcFileName: uploaded.name });
  const polRetry = await pollBatchJob({ baseUrl, apiKey: SECRET_KEY, jobName: subRetry.name, intervalMs: 1, sleepImpl: noSleep });
  assert.equal(polRetry.state, "JOB_STATE_SUCCEEDED");

  // Failed job rejects and masks API key
  forceMode = "fail-job";
  const subFail = await submitBatchJob({ baseUrl, apiKey: SECRET_KEY, srcFileName: uploaded.name });
  await assert.rejects(
    pollBatchJob({ baseUrl, apiKey: SECRET_KEY, jobName: subFail.name, intervalMs: 1, sleepImpl: noSleep }),
    (err) => err.message.includes("JOB_STATE_FAILED") && !err.message.includes(SECRET_KEY) && err.message.includes("***"),
  );

  // Timeout rejects cleanly
  forceMode = null;
  const subTimeout = await submitBatchJob({ baseUrl, apiKey: SECRET_KEY, srcFileName: uploaded.name });
  await assert.rejects(
    pollBatchJob({ baseUrl, apiKey: SECRET_KEY, jobName: subTimeout.name, intervalMs: 1, timeoutMs: 0, sleepImpl: noSleep }),
    /timed out/,
  );

  // HTTP 403 masks secret key in error
  forceMode = "auth-error";
  await assert.rejects(
    uploadJsonlFile({ baseUrl, apiKey: SECRET_KEY, jsonl: "{}\n" }),
    (err) => err.message.includes("403") && !err.message.includes(SECRET_KEY) && err.message.includes("***"),
  );

  // Slow onRow processing must not consume network read timeout (Bugbot fix)
  forceMode = null;
  chunkStreamQueues.set(
    polled.outputFileName,
    Array.from({ length: 24 }, (_, k) => Buffer.from(JSON.stringify({
      key: `slow-${k}`,
      response: { candidates: [{ finishReason: "STOP", content: { parts: [{ text: "ok" }] } }] },
    }) + "\n", "utf8")),
  );
  let slowRows = 0;
  const slowStats = await downloadBatchResults({
    baseUrl,
    apiKey: SECRET_KEY,
    outputFileName: polled.outputFileName,
    timeoutMs: 1000,
    onRow: async () => {
      slowRows++;
      await new Promise((r) => setTimeout(r, 55));
    },
  });
  chunkStreamQueues.delete(polled.outputFileName);
  assert.equal(slowStats.rowCount, 24);
  assert.equal(slowRows, 24);

  // HTTP 500 during download throws and masks API key
  forceMode = "dl-500";
  await assert.rejects(
    downloadBatchResults({ baseUrl, apiKey: SECRET_KEY, outputFileName: "files/out-job-1" }),
    (err) => err.message.includes("500") && !err.message.includes(SECRET_KEY) && err.message.includes("***"),
  );

  // Mid-stream socket error throws rather than returning []
  forceMode = "stream-error";
  await assert.rejects(
    downloadBatchResults({ baseUrl, apiKey: SECRET_KEY, outputFileName: "files/out-job-1", onRow: () => {} }),
    /Batch download|aborted|closed|Invalid batch JSONL/i,
  );

  // Empty JSONL output on non-empty batch throws instead of silently succeeding with 0 rows
  forceMode = "empty-out";
  await assert.rejects(
    runBatchChunked({
      items: [{ key: "empty-check", resolution: "4K", request: { contents: [{ parts: [{ text: "x" }] }] } }],
      model: NB3_MODEL,
      baseUrl,
      apiKey: SECRET_KEY,
      intervalMs: 1,
      sleepImpl: noSleep,
      log: () => {},
    }),
    /returned 0 JSONL rows/,
  );
  console.log("batch-gemini error handling, streaming errors & empty-output guard: OK");
} finally {
  server.close();
}
