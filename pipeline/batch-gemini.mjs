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

/** Formats `{ key, request }` items as NDJSON/JSONL for Gemini Files API batch input. */
export function buildJsonl(items) {
  if (!Array.isArray(items)) throw new Error("buildJsonl: items must be an array");
  if (!items.length) return "";
  return items.map((item, idx) => {
    if (!item || typeof item.key !== "string" || !item.key) {
      throw new Error(`buildJsonl: item at index ${idx} missing string key`);
    }
    if (!item.request || typeof item.request !== "object") {
      throw new Error(`buildJsonl: item ${item.key} missing request object`);
    }
    return JSON.stringify({ key: item.key, request: item.request });
  }).join("\n") + "\n";
}

/** Parses Gemini Batch output JSONL lines into `[{ key, response, error, raw }]`. */
export function parseBatchJsonl(text) {
  const lines = String(text || "").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  return lines.map((line, idx) => {
    let obj;
    try {
      obj = JSON.parse(line);
    } catch (e) {
      throw new Error(`Invalid batch JSONL at line ${idx + 1}: ${e.message}`);
    }
    return {
      key: obj.key ?? obj.custom_id ?? null,
      response: obj.response ?? null,
      error: obj.error ?? null,
      raw: obj,
    };
  });
}

/** Uploads batch input JSONL via `POST /upload/v1beta/files` (multipart/related). */
export async function uploadJsonlFile({
  baseUrl,
  apiKey,
  jsonl,
  displayName = "itaverso-batch.jsonl",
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
      signal: AbortSignal.timeout(120_000),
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
        batchStats: data.batchStats || data.metadata?.batchStats || null,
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

/** Downloads and parses batch JSONL results from `outputFileName`. */
export async function downloadBatchResults({
  baseUrl,
  apiKey,
  outputFileName,
  fetchImpl = globalThis.fetch,
} = {}) {
  const { url, key } = resolveEndpoint({ baseUrl, apiKey });
  if (!outputFileName) throw new Error("downloadBatchResults: outputFileName is required");
  const cleanFile = String(outputFileName).replace(/^\/+/, "");

  let resp;
  try {
    resp = await fetchImpl(`${url}/download/v1beta/${cleanFile}:download?alt=media`, {
      method: "GET",
      headers: { "x-goog-api-key": key },
      signal: AbortSignal.timeout(120_000),
    });
  } catch (e) {
    throw new Error(maskSecret(`Batch download ${cleanFile} network error: ${e.message}`, key));
  }

  const text = await resp.text().catch(() => "");
  if (!resp.ok) {
    throw new Error(maskSecret(`Batch download ${cleanFile} failed (${resp.status}): ${text.slice(0, 300)}`, key));
  }
  return parseBatchJsonl(text);
}

/**
 * Runs batch requests sequentially chunk-by-chunk (upload -> submit -> poll until
 * JOB_STATE_SUCCEEDED -> download -> compute 50%-off Batch ledger totals).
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
  resolution = "2K",
  estimateUsd = estimateGeminiUsd,
  onChunk = null,
  fetchImpl = globalThis.fetch,
  sleepImpl,
  log = console.log,
} = {}) {
  const chunks = chunkBatchRequests(items, { maxRequests, maxTokens });
  const itemByKey = new Map(items.map((it) => [it.key, it]));
  const jobs = [];
  const results = [];
  const byKey = new Map();
  const ledger = [];
  let totalUsd = 0;
  let succeeded = 0;
  let failed = 0;
  let promptTokens = 0;
  let thoughtsTokens = 0;
  let candidatesTokens = 0;

  for (let idx = 0; idx < chunks.length; idx++) {
    const chunk = chunks[idx];
    const label = `${displayName}-c${idx + 1}of${chunks.length}`;
    const jsonl = buildJsonl(chunk);
    const uploaded = await uploadJsonlFile({
      baseUrl,
      apiKey,
      jsonl,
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
    log(`batch chunk ${idx + 1}/${chunks.length}: submitted ${submitted.name} (${chunk.length} items)`);
    const polled = await pollBatchJob({
      baseUrl,
      apiKey,
      jobName: submitted.name,
      intervalMs,
      timeoutMs,
      fetchImpl,
      sleepImpl,
    });
    if (!polled.outputFileName) {
      throw new Error(`Batch job ${submitted.name} succeeded without an output file name`);
    }
    const rows = await downloadBatchResults({
      baseUrl,
      apiKey,
      outputFileName: polled.outputFileName,
      fetchImpl,
    });

    let chunkUsd = 0;
    for (const row of rows) {
      const src = itemByKey.get(row.key);
      const usage = row.response?.usageMetadata || null;
      const ok = Boolean(row.response && !row.error && row.response.candidates?.length);
      const itemRes = src?.resolution || resolution;
      const imageCount = src?.imageCount ?? 1;
      const costUsd = ok ? estimateUsd(usage, { resolution: itemRes, batch: true, imageCount }) : 0;

      if (ok) succeeded++;
      else failed++;
      totalUsd += costUsd;
      chunkUsd += costUsd;
      if (usage) {
        promptTokens += usage.promptTokenCount || 0;
        thoughtsTokens += usage.thoughtsTokenCount || 0;
        candidatesTokens += usage.candidatesTokenCount || 0;
      }
      const entry = {
        key: row.key,
        chunk: idx + 1,
        job: submitted.name,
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
      };
      ledger.push(entry);
      results.push(row);
      if (row.key) byKey.set(row.key, row);
    }

    jobs.push({
      chunk: idx + 1,
      requests: chunk.length,
      inputFile: uploaded.name,
      jobName: submitted.name,
      outputFileName: polled.outputFileName,
      state: polled.state,
      cost_usd: +chunkUsd.toFixed(6),
    });
    log(`batch chunk ${idx + 1}/${chunks.length}: ${polled.state}, ${rows.length} result(s), $${chunkUsd.toFixed(4)} (50% batch rate)`);
    if (onChunk) await onChunk({ chunkIndex: idx, totalChunks: chunks.length, job: polled, results: rows });
  }

  return {
    chunks: chunks.length,
    jobs,
    results,
    byKey,
    ledger,
    totals: {
      requests: items.length,
      succeeded,
      failed,
      cost_usd: +totalUsd.toFixed(6),
      prompt_tokens: promptTokens,
      thoughts_tokens: thoughtsTokens,
      candidates_tokens: candidatesTokens,
    },
  };
}
