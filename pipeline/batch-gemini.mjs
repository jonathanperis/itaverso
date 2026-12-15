// Gemini Files API + :batchGenerateContent runner (#259).
// Splits oversized batches sequentially so no single chunk exceeds 250 requests or
// 1.5M estimated input tokens (Tier 1 enqueued limit: 2,000,000 tokens), waiting for
// JOB_STATE_SUCCEEDED before submitting the next chunk.
import crypto from "node:crypto";
import { NB3_MODEL, estimateGeminiUsd } from "./gemini-nb3.mjs";

export const DEFAULT_GEMINI_BASE_URL = "https://generativelanguage.googleapis.com";
export const TIER1_ENQUEUED_TOKEN_CAP = 2_000_000;
export const DEFAULT_CHUNK_MAX_REQUESTS = 250;
export const DEFAULT_CHUNK_MAX_TOKENS = 1_500_000;

export function maskSecret(value, ...secrets) {
  let text = String(value ?? "");
  for (const s of [...secrets, process.env.GEMINI_API_KEY]) {
    if (s) text = text.split(s).join("***");
  }
  return text.replace(/([?&]key=)[^&\s"']+/gi, "$1***");
}

function resolveEndpoint({ baseUrl, apiKey } = {}) {
  const url = String(baseUrl || process.env.GEMINI_BASE_URL || DEFAULT_GEMINI_BASE_URL).replace(/\/+$/, "");
  const key = String(apiKey ?? process.env.GEMINI_API_KEY ?? "");
  if (!key) throw new Error("GEMINI_API_KEY is required");
  return { url, key };
}

/** Conservative input-token estimate for one batch item `{ key, request }`. */
export function estimateRequestTokens(item) {
  if (Number.isFinite(item?.estimatedTokens) && item.estimatedTokens > 0) {
    return Math.ceil(item.estimatedTokens);
  }
  const req = item?.request || item || {};
  let tokens = 64;
  const addParts = (parts) => {
    if (!Array.isArray(parts)) return;
    for (const part of parts) {
      if (!part || typeof part !== "object") continue;
      if (typeof part.text === "string") tokens += Math.ceil(part.text.length / 4);
      const inline = part.inline_data || part.inlineData;
      if (inline) {
        const mime = String(inline.mime_type || inline.mimeType || "");
        tokens += mime.startsWith("image/") || !mime ? 1120 : Math.ceil(String(inline.data || "").length / 4);
      }
    }
  };
  for (const content of req.contents || []) addParts(content?.parts);
  addParts(req.systemInstruction?.parts || req.system_instruction?.parts);
  return Math.max(1, tokens);
}

/**
 * Splits `items` into sequential chunks honoring Tier 1's 2M enqueued token cap:
 * no chunk exceeds `maxRequests` (clamped <= 250) OR `maxTokens` (clamped <= 1.5M).
 */
export function chunkBatchRequests(
  items,
  { maxRequests = DEFAULT_CHUNK_MAX_REQUESTS, maxTokens = DEFAULT_CHUNK_MAX_TOKENS } = {},
) {
  if (!Array.isArray(items)) throw new Error("chunkBatchRequests: items must be an array");
  const rawReq = Number(maxRequests);
  const rawTok = Number(maxTokens);
  if (!Number.isFinite(rawReq) || rawReq < 1) throw new Error("maxRequests must be >= 1");
  if (!Number.isFinite(rawTok) || rawTok < 1) throw new Error("maxTokens must be >= 1");
  const reqCap = Math.min(DEFAULT_CHUNK_MAX_REQUESTS, Math.floor(rawReq));
  const tokCap = Math.min(DEFAULT_CHUNK_MAX_TOKENS, Math.floor(rawTok));

  const chunks = [];
  let cur = [];
  let curTokens = 0;
  for (const item of items) {
    const est = estimateRequestTokens(item);
    if (est > TIER1_ENQUEUED_TOKEN_CAP) {
      throw new Error(`Batch item ${item?.key ?? "(unknown)"} estimated at ${est} tokens exceeds Tier 1 cap (${TIER1_ENQUEUED_TOKEN_CAP})`);
    }
    if (cur.length > 0 && (cur.length >= reqCap || curTokens + est > tokCap)) {
      chunks.push(cur);
      cur = [];
      curTokens = 0;
    }
    cur.push(item);
    curTokens += est;
  }
  if (cur.length > 0) chunks.push(cur);
  return chunks;
}

/** Parses a single trimmed non-empty JSONL response line. */
function parseBatchRow(line, lineNumber) {
  let obj;
  try {
    obj = JSON.parse(line);
  } catch (e) {
    throw new Error(`Invalid batch JSONL at line ${lineNumber}: ${e.message}`);
  }
  return {
    key: obj.key ?? obj.custom_id ?? null,
    response: obj.response ?? null,
    error: obj.error ?? null,
    raw: obj,
  };
}

function validateBatchItems(items, caller) {
  if (!Array.isArray(items)) throw new Error(`${caller}: items must be an array`);
  for (let idx = 0; idx < items.length; idx++) {
    const item = items[idx];
    if (!item || typeof item.key !== "string" || !item.key) {
      throw new Error(`${caller}: item at index ${idx} missing string key`);
    }
    if (!item.request || typeof item.request !== "object") {
      throw new Error(`${caller}: item ${item.key} missing request object`);
    }
  }
}

/** Formats `{ key, request }` items as NDJSON/JSONL for Gemini Files API batch input. */
export function buildJsonl(items) {
  validateBatchItems(items, "buildJsonl");
  if (!items.length) return "";
  return items.map((item) => JSON.stringify({ key: item.key, request: item.request })).join("\n") + "\n";
}

/** Formats `{ key, request }` items into a UTF-8 JSONL Buffer without building a single huge string. */
export function buildJsonlBuffer(items) {
  validateBatchItems(items, "buildJsonlBuffer");
  if (!items.length) return Buffer.alloc(0);
  return Buffer.concat(items.map((item) => Buffer.from(`${JSON.stringify({ key: item.key, request: item.request })}\n`, "utf8")));
}

/** Parses Gemini Batch output JSONL lines into `[{ key, response, error, raw }]`. */
export function parseBatchJsonl(text) {
  const lines = String(text || "").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  return lines.map((line, idx) => parseBatchRow(line, idx + 1));
}

/** Uploads batch input JSONL via `POST /upload/v1beta/files` (multipart/related). */
export async function uploadJsonlFile({
  baseUrl,
  apiKey,
  jsonl,
  displayName = "itaverso-batch.jsonl",
  timeoutMs = 300_000,
  fetchImpl = globalThis.fetch,
} = {}) {
  const { url, key } = resolveEndpoint({ baseUrl, apiKey });
  const boundary = `itaverso_${crypto.randomBytes(12).toString("hex")}`;
  const metaPart = JSON.stringify({ file: { displayName, mimeType: "application/jsonl" } });
  const payloadBuf = Buffer.isBuffer(jsonl) ? jsonl : Buffer.from(String(jsonl ?? ""), "utf8");
  const body = Buffer.concat([
    Buffer.from(
      `--${boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n${metaPart}\r\n` +
      `--${boundary}\r\nContent-Type: application/jsonl; charset=UTF-8\r\n\r\n`,
      "utf8",
    ),
    payloadBuf,
    Buffer.from(`\r\n--${boundary}--\r\n`, "utf8"),
  ]);

  let resp;
  try {
    resp = await fetchImpl(`${url}/upload/v1beta/files`, {
      method: "POST",
      headers: {
        "x-goog-api-key": key,
        "X-Goog-Upload-Protocol": "multipart",
        "Content-Type": `multipart/related; boundary=${boundary}`,
        "Content-Length": String(body.length),
      },
      body,
      signal: AbortSignal.timeout(Math.max(1000, Number(timeoutMs) || 300_000)),
    });
  } catch (e) {
    throw new Error(maskSecret(`Files API upload network error: ${e.message}`, key));
  }

  const text = await resp.text().catch(() => "");
  if (!resp.ok) {
    throw new Error(maskSecret(`Files API upload failed (${resp.status}): ${text.slice(0, 300)}`, key));
  }
  let data = {};
  try { data = JSON.parse(text); } catch { /* handled below */ }
  const file = data.file || data;
  if (!file?.name && !file?.uri) {
    throw new Error("Files API upload response missing file.name/uri");
  }
  return {
    name: file.name || null,
    uri: file.uri || null,
    displayName: file.displayName || displayName,
    mimeType: file.mimeType || "application/jsonl",
    sizeBytes: Number(file.sizeBytes ?? payloadBuf.length),
    state: file.state || "ACTIVE",
    raw: data,
  };
}

/** Submits a batch job via `POST /v1beta/models/${model}:batchGenerateContent`. */
export async function submitBatchJob({
  baseUrl,
  apiKey,
  model = NB3_MODEL,
  srcFileName,
  displayName = "itaverso-batch",
  fetchImpl = globalThis.fetch,
} = {}) {
  const { url, key } = resolveEndpoint({ baseUrl, apiKey });
  if (!srcFileName) throw new Error("submitBatchJob: srcFileName is required");

  let resp;
  try {
    resp = await fetchImpl(`${url}/v1beta/models/${encodeURIComponent(model)}:batchGenerateContent`, {
      method: "POST",
      headers: {
        "x-goog-api-key": key,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({
        batch: {
          displayName,
          inputConfig: { fileName: srcFileName },
        },
      }),
      signal: AbortSignal.timeout(60_000),
    });
  } catch (e) {
    throw new Error(maskSecret(`Batch submit network error: ${e.message}`, key));
  }

  const text = await resp.text().catch(() => "");
  if (!resp.ok) {
    throw new Error(maskSecret(`Batch submit failed (${resp.status}): ${text.slice(0, 300)}`, key));
  }
  let data = {};
  try { data = JSON.parse(text); } catch {
    throw new Error("Batch submit returned invalid JSON");
  }
  const name = data.name || data.batch?.name;
  if (!name) throw new Error("Batch submit response missing job name");
  const state = data.state || data.metadata?.state || data.batch?.state || "JOB_STATE_PENDING";
  return { name, state, raw: data };
}

/** Polls `GET /v1beta/${jobName}` until `JOB_STATE_SUCCEEDED` or throws on failure/timeout. */
export async function pollBatchJob({
  baseUrl,
  apiKey,
  jobName,
  intervalMs = 5000,
  timeoutMs = 3_600_000,
  fetchImpl = globalThis.fetch,
  sleepImpl = (ms) => new Promise((r) => setTimeout(r, ms)),
} = {}) {
  const { url, key } = resolveEndpoint({ baseUrl, apiKey });
  if (!jobName) throw new Error("pollBatchJob: jobName is required");
  const cleanName = String(jobName).replace(/^\/+/, "");
  const deadline = Date.now() + Math.max(0, Number(timeoutMs));

  for (;;) {
    let resp;
    try {
      resp = await fetchImpl(`${url}/v1beta/${cleanName}`, {
        method: "GET",
        headers: { "x-goog-api-key": key },
        signal: AbortSignal.timeout(30_000),
      });
    } catch (e) {
      if (Date.now() >= deadline) {
        throw new Error(maskSecret(`Batch poll ${cleanName} timed out after network error: ${e.message}`, key));
      }
      await sleepImpl(intervalMs);
      continue;
    }

    const text = await resp.text().catch(() => "");
    if (!resp.ok) {
      if ((resp.status === 429 || resp.status >= 500) && Date.now() < deadline) {
        await sleepImpl(intervalMs);
        continue;
      }
      throw new Error(maskSecret(`Batch poll ${cleanName} failed (${resp.status}): ${text.slice(0, 300)}`, key));
    }

    let data = {};
    try { data = JSON.parse(text); } catch {
      throw new Error(maskSecret(`Batch poll ${cleanName} returned invalid JSON`, key));
    }

    const state =
      data.state ||
      data.metadata?.state ||
      data.batch?.state ||
      (data.done === true ? (data.error ? "JOB_STATE_FAILED" : "JOB_STATE_SUCCEEDED") : "JOB_STATE_PENDING");

    if (state === "JOB_STATE_SUCCEEDED" || (data.done === true && !data.error)) {
      const outputFileName =
        data.dest?.fileName ||
        data.outputConfig?.fileName ||
        data.response?.responsesFile ||
        data.metadata?.output?.responsesFile ||
        data.batch?.dest?.fileName ||
        data.responsesFile ||
        null;
      return {
        name: cleanName,
        state: "JOB_STATE_SUCCEEDED",
        outputFileName,
        batchStats: data.batchStats || data.metadata?.batchStats || data.response?.batchStats || null,
        raw: data,
      };
    }

    if (
      state === "JOB_STATE_FAILED" ||
      state === "JOB_STATE_CANCELLED" ||
      state === "JOB_STATE_EXPIRED" ||
      (data.done === true && data.error)
    ) {
      const errDetail = data.error ? JSON.stringify(data.error).slice(0, 300) : "";
      throw new Error(maskSecret(`Batch job ${cleanName} ended in ${state}${errDetail ? `: ${errDetail}` : ""}`, key));
    }

    if (Date.now() >= deadline) {
      throw new Error(maskSecret(`Batch job ${cleanName} timed out after ${timeoutMs} ms (state: ${state})`, key));
    }
    await sleepImpl(intervalMs);
  }
}

async function readErrorSnippet(resp, limit = 1024) {
  if (resp.body && typeof resp.body[Symbol.asyncIterator] === "function") {
    const chunks = [];
    let total = 0;
    try {
      for await (const chunk of resp.body) {
        const buf = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
        const take = Math.min(buf.length, limit - total);
        if (take > 0) chunks.push(buf.subarray(0, take));
        total += take;
        if (total >= limit) break;
      }
    } catch {
      // fall through with collected prefix
    }
    return Buffer.concat(chunks).toString("utf8");
  }
  if (resp.body && typeof resp.body.getReader === "function") {
    const reader = resp.body.getReader();
    const chunks = [];
    let total = 0;
    try {
      while (total < limit) {
        const { done, value } = await reader.read();
        if (done || !value) break;
        const buf = Buffer.from(value);
        const take = Math.min(buf.length, limit - total);
        chunks.push(buf.subarray(0, take));
        total += take;
      }
      await reader.cancel().catch(() => {});
    } catch {
      // fall through with collected prefix
    }
    return Buffer.concat(chunks).toString("utf8");
  }
  return String(await resp.text().catch(() => "")).slice(0, limit);
}

/**
 * Downloads and streams/parses batch JSONL results from `outputFileName`.
 * Avoids V8's ~512 MB max string limit by splitting raw byte chunks on `0x0a` (`\n`).
 * When `onRow` is supplied, invokes `await onRow(row)` per line and returns `{ rowCount, downloadedBytes, contentType }`.
 * Otherwise returns all parsed rows as an array.
 */
export async function downloadBatchResults({
  baseUrl,
  apiKey,
  outputFileName,
  timeoutMs = 600_000,
  onRow = null,
  rowConcurrency = 4,
  fetchImpl = globalThis.fetch,
} = {}) {
  const { url, key } = resolveEndpoint({ baseUrl, apiKey });
  if (!outputFileName) throw new Error("downloadBatchResults: outputFileName is required");
  const cleanFile = String(outputFileName).replace(/^\/+/, "");
  const readTimeoutMs = Math.max(1000, Number(timeoutMs) || 600_000);
  const conc = Math.max(1, Math.min(16, Math.floor(Number(rowConcurrency) || 4)));
  const ac = new AbortController();

  const withReadTimeout = async (promise, label) => {
    let timer;
    try {
      return await Promise.race([
        promise,
        new Promise((_, reject) => {
          timer = setTimeout(() => {
            const err = new Error(`Batch download ${cleanFile} ${label} timed out after ${readTimeoutMs} ms`);
            ac.abort(err);
            reject(err);
          }, readTimeoutMs);
        }),
      ]);
    } finally {
      if (timer) clearTimeout(timer);
    }
  };

  let resp;
  try {
    resp = await withReadTimeout(
      fetchImpl(`${url}/download/v1beta/${cleanFile}:download?alt=media`, {
        method: "GET",
        headers: { "x-goog-api-key": key },
        signal: ac.signal,
      }),
      "headers",
    );
  } catch (e) {
    throw new Error(maskSecret(`Batch download ${cleanFile} network error: ${e.message}`, key));
  }

  const contentType = resp.headers?.get?.("content-type") || "";
  if (!resp.ok) {
    const snippet = await withReadTimeout(readErrorSnippet(resp, 1024), "error body").catch(() => "");
    throw new Error(maskSecret(`Batch download ${cleanFile} failed (${resp.status}): ${snippet.slice(0, 300)}`, key));
  }

  const rows = onRow ? null : [];
  let lineNumber = 0;
  let rowCount = 0;
  let downloadedBytes = 0;
  const lineParts = [];
  const inFlight = new Set();
  let firstErr = null;

  const waitRowSlot = async () => {
    while (inFlight.size >= conc && !firstErr) {
      await Promise.race(inFlight);
    }
    if (firstErr) throw firstErr;
  };

  const processLineStr = async (rawLine) => {
    const line = rawLine.trim();
    if (!line) return;
    lineNumber++;
    const row = parseBatchRow(line, lineNumber);
    rowCount++;
    if (onRow) {
      await waitRowSlot();
      const p = Promise.resolve().then(() => onRow(row)).catch((err) => {
        if (!firstErr) firstErr = err;
      }).finally(() => {
        inFlight.delete(p);
      });
      inFlight.add(p);
    } else {
      rows.push(row);
    }
  };

  const feedChunk = async (rawChunk) => {
    const chunkBuf = Buffer.isBuffer(rawChunk) ? rawChunk : Buffer.from(rawChunk);
    downloadedBytes += chunkBuf.length;
    let start = 0;
    for (;;) {
      const nl = chunkBuf.indexOf(0x0a, start);
      if (nl === -1) {
        if (start < chunkBuf.length) {
          lineParts.push(Buffer.from(chunkBuf.subarray(start)));
        }
        break;
      }
      if (nl > start) lineParts.push(chunkBuf.subarray(start, nl));
      const lineBuf = lineParts.length === 1 ? lineParts[0] : Buffer.concat(lineParts);
      lineParts.length = 0;
      await processLineStr(lineBuf.toString("utf8"));
      start = nl + 1;
    }
  };

  const flushTail = async () => {
    if (!lineParts.length) return;
    const tailBuf = lineParts.length === 1 ? lineParts[0] : Buffer.concat(lineParts);
    lineParts.length = 0;
    await processLineStr(tailBuf.toString("utf8"));
  };

  try {
    if (resp.body && typeof resp.body[Symbol.asyncIterator] === "function") {
      const iter = resp.body[Symbol.asyncIterator]();
      try {
        for (;;) {
          if (onRow && inFlight.size >= conc) await waitRowSlot();
          const { done, value } = await withReadTimeout(iter.next(), "stream read");
          if (done) break;
          if (value) await feedChunk(value);
        }
        await flushTail();
      } catch (e) {
        await iter.return?.().catch(() => {});
        throw e;
      }
    } else if (resp.body && typeof resp.body.getReader === "function") {
      const reader = resp.body.getReader();
      try {
        for (;;) {
          if (onRow && inFlight.size >= conc) await waitRowSlot();
          const { done, value } = await withReadTimeout(reader.read(), "stream read");
          if (done) break;
          if (value) await feedChunk(value);
        }
        await flushTail();
      } catch (e) {
        await reader.cancel().catch(() => {});
        throw e;
      }
    } else {
      const text = await withReadTimeout(resp.text(), "body");
      downloadedBytes = Buffer.byteLength(text, "utf8");
      for (const line of String(text || "").split(/\r?\n/)) {
        await processLineStr(line);
      }
    }
    if (inFlight.size) await Promise.all(inFlight);
    if (firstErr) throw firstErr;
  } catch (e) {
    if (inFlight.size) await Promise.allSettled(inFlight);
    const msg = String(e?.message || e);
    if (msg.startsWith("Invalid batch JSONL") || msg.startsWith(`Batch download ${cleanFile}`)) {
      throw new Error(maskSecret(msg, key));
    }
    throw new Error(maskSecret(`Batch download ${cleanFile} failed: ${msg}`, key));
  }

  return onRow ? { rowCount, downloadedBytes, contentType } : rows;
}

function createBatchAccumulator({ requests = 0, storeResponses = true } = {}) {
  return {
    requests,
    storeResponses,
    jobs: [],
    results: [],
    byKey: new Map(),
    ledger: [],
    totalUsd: 0,
    succeeded: 0,
    failed: 0,
    promptTokens: 0,
    thoughtsTokens: 0,
    candidatesTokens: 0,
  };
}

function finishBatchAccumulator(acc, chunks, { useProcessedCount = false } = {}) {
  return {
    chunks,
    jobs: acc.jobs,
    results: acc.results,
    byKey: acc.byKey,
    ledger: acc.ledger,
    totals: {
      requests: useProcessedCount ? acc.succeeded + acc.failed : acc.requests,
      succeeded: acc.succeeded,
      failed: acc.failed,
      cost_usd: +acc.totalUsd.toFixed(6),
      prompt_tokens: acc.promptTokens,
      thoughts_tokens: acc.thoughtsTokens,
      candidates_tokens: acc.candidatesTokens,
    },
  };
}

async function collectBatchJob({
  jobName,
  chunkIndex,
  totalChunks,
  inputFile = null,
  submittedRequests = null,
  itemByKey = null,
  baseUrl,
  apiKey,
  intervalMs,
  timeoutMs,
  downloadTimeoutMs,
  resolution,
  estimateUsd,
  onRow,
  onChunk,
  fetchImpl,
  sleepImpl,
  log,
  acc,
}) {
  const polled = await pollBatchJob({
    baseUrl,
    apiKey,
    jobName,
    intervalMs,
    timeoutMs,
    fetchImpl,
    sleepImpl,
  });
  log(`batch chunk ${chunkIndex + 1}/${totalChunks}: ${polled.state}, output=${polled.outputFileName || "(none)"}, stats=${JSON.stringify(polled.batchStats || null)}`);
  if (!polled.outputFileName) {
    throw new Error(`Batch job ${jobName} succeeded without an output file name`);
  }

  let chunkUsd = 0;
  let chunkSucceeded = 0;
  let chunkFailed = 0;
  let sampleError = null;
  const chunkRows = acc.storeResponses ? [] : null;

  const dl = await downloadBatchResults({
    baseUrl,
    apiKey,
    outputFileName: polled.outputFileName,
    timeoutMs: downloadTimeoutMs,
    fetchImpl,
    onRow: async (row) => {
      const src = row.key && itemByKey ? itemByKey.get(row.key) : null;
      const usage = row.response?.usageMetadata || null;
      const ok = Boolean(row.response && !row.error && row.response.candidates?.length);
      const itemRes = src?.resolution || resolution;
      const imageCount = src?.imageCount ?? 1;
      const costUsd = ok ? estimateUsd(usage, { resolution: itemRes, batch: true, imageCount }) : 0;

      if (ok) {
        acc.succeeded++;
        chunkSucceeded++;
      } else {
        acc.failed++;
        chunkFailed++;
        if (!sampleError) {
          const detail = row.error || row.response?.promptFeedback || row.raw;
          sampleError = maskSecret(JSON.stringify(detail).slice(0, 240), apiKey);
        }
      }
      acc.totalUsd += costUsd;
      chunkUsd += costUsd;
      if (usage) {
        acc.promptTokens += usage.promptTokenCount || 0;
        acc.thoughtsTokens += usage.thoughtsTokenCount || 0;
        acc.candidatesTokens += usage.candidatesTokenCount || 0;
      }

      acc.ledger.push({
        key: row.key,
        chunk: chunkIndex + 1,
        job: jobName,
        ok,
        resolution: itemRes,
        batch: true,
        cost_usd: +costUsd.toFixed(6),
        usage_tokens: usage ? {
          prompt: usage.promptTokenCount ?? null,
          thoughts: usage.thoughtsTokenCount ?? null,
          candidates: usage.candidatesTokenCount ?? null,
          total: usage.totalTokenCount ?? null,
        } : null,
        error: row.error || null,
      });

      if (acc.storeResponses) {
        chunkRows.push(row);
        acc.results.push(row);
        if (row.key) acc.byKey.set(row.key, row);
      }
      if (onRow) {
        await onRow(row, { chunk: chunkIndex + 1, job: jobName, ok, costUsd, usage });
      }
    },
  });

  if (dl.rowCount === 0 && (submittedRequests == null || submittedRequests > 0)) {
    throw new Error(maskSecret(
      `Batch job ${jobName} returned 0 JSONL rows (output=${polled.outputFileName}, bytes=${dl.downloadedBytes}, contentType=${dl.contentType || "?"}, stats=${JSON.stringify(polled.batchStats || null)})`,
      apiKey,
    ));
  }

  acc.jobs.push({
    chunk: chunkIndex + 1,
    requests: submittedRequests ?? dl.rowCount,
    inputFile,
    jobName,
    outputFileName: polled.outputFileName,
    state: polled.state,
    batchStats: polled.batchStats || null,
    downloadedBytes: dl.downloadedBytes,
    rows: dl.rowCount,
    succeeded: chunkSucceeded,
    failed: chunkFailed,
    cost_usd: +chunkUsd.toFixed(6),
  });
  const mbStr = (dl.downloadedBytes / 1048576).toFixed(1);
  const errNote = sampleError ? ` | first error: ${sampleError}` : "";
  log(`batch chunk ${chunkIndex + 1}/${totalChunks}: ${dl.rowCount} row(s) (${mbStr} MB), ${chunkSucceeded} ok, ${chunkFailed} failed, $${chunkUsd.toFixed(4)} (50% batch rate)${errNote}`);
  if (onChunk) await onChunk({ chunkIndex, totalChunks, job: polled, results: chunkRows || [] });
}

/**
 * Runs batch requests sequentially chunk-by-chunk (upload -> submit -> poll until
 * JOB_STATE_SUCCEEDED -> stream download -> compute 50%-off Batch ledger totals).
 */
export async function runBatchChunked({
  items,
  model = NB3_MODEL,
  baseUrl,
  apiKey,
  displayName = "itaverso-batch",
  maxRequests = DEFAULT_CHUNK_MAX_REQUESTS,
  maxTokens = DEFAULT_CHUNK_MAX_TOKENS,
  intervalMs = 5000,
  timeoutMs = 3_600_000,
  downloadTimeoutMs = 600_000,
  resolution = "2K",
  estimateUsd = estimateGeminiUsd,
  onRow = null,
  storeResponses = !onRow,
  onChunk = null,
  fetchImpl = globalThis.fetch,
  sleepImpl,
  log = console.log,
} = {}) {
  const chunks = chunkBatchRequests(items, { maxRequests, maxTokens });
  const itemByKey = new Map(items.map((it) => [it.key, it]));
  const acc = createBatchAccumulator({ requests: items.length, storeResponses });

  for (let idx = 0; idx < chunks.length; idx++) {
    const chunk = chunks[idx];
    const label = `${displayName}-c${idx + 1}of${chunks.length}`;
    const jsonlBuf = buildJsonlBuffer(chunk);
    const uploaded = await uploadJsonlFile({
      baseUrl,
      apiKey,
      jsonl: jsonlBuf,
      displayName: `${label}.jsonl`,
      fetchImpl,
    });
    const submitted = await submitBatchJob({
      baseUrl,
      apiKey,
      model,
      srcFileName: uploaded.name,
      displayName: label,
      fetchImpl,
    });
    log(`batch chunk ${idx + 1}/${chunks.length}: submitted ${submitted.name} (${chunk.length} items, ${(uploaded.sizeBytes / 1048576).toFixed(1)} MB input)`);
    await collectBatchJob({
      jobName: submitted.name,
      chunkIndex: idx,
      totalChunks: chunks.length,
      inputFile: uploaded.name,
      submittedRequests: chunk.length,
      itemByKey,
      baseUrl,
      apiKey,
      intervalMs,
      timeoutMs,
      downloadTimeoutMs,
      resolution,
      estimateUsd,
      onRow,
      onChunk,
      fetchImpl,
      sleepImpl,
      log,
      acc,
    });
  }

  return finishBatchAccumulator(acc, chunks.length);
}

/**
 * Resumes already-submitted Gemini batch job names (`batches/...`), streaming their
 * output JSONL files without uploading or resubmitting new requests.
 */
export async function resumeBatchJobs({
  jobNames,
  baseUrl,
  apiKey,
  intervalMs = 5000,
  timeoutMs = 3_600_000,
  downloadTimeoutMs = 600_000,
  resolution = "2K",
  estimateUsd = estimateGeminiUsd,
  onRow = null,
  storeResponses = !onRow,
  onChunk = null,
  fetchImpl = globalThis.fetch,
  sleepImpl,
  log = console.log,
} = {}) {
  if (!Array.isArray(jobNames) || !jobNames.length) {
    throw new Error("resumeBatchJobs: jobNames must be a non-empty array");
  }
  const acc = createBatchAccumulator({ requests: 0, storeResponses });
  for (let idx = 0; idx < jobNames.length; idx++) {
    const jobName = String(jobNames[idx] || "").trim();
    if (!jobName) throw new Error(`resumeBatchJobs: empty job name at index ${idx}`);
    await collectBatchJob({
      jobName,
      chunkIndex: idx,
      totalChunks: jobNames.length,
      baseUrl,
      apiKey,
      intervalMs,
      timeoutMs,
      downloadTimeoutMs,
      resolution,
      estimateUsd,
      onRow,
      onChunk,
      fetchImpl,
      sleepImpl,
      log,
      acc,
    });
  }
  return finishBatchAccumulator(acc, jobNames.length, { useProcessedCount: true });
}
