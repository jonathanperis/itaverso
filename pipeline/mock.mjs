// Free stand-ins for the paid services, used only by the CI self-test (PIPELINE_MOCK=1):
// a "renderer" that draws a synthetic pattern in canvas coordinates (so overlapping
// frames agree, like real renders) and a local fake HTTP server supporting xAI
// /v1/images/edits and Gemini :generateContent (NB2.1 and NB3 UPSCALE/MASK/SVG_LAYERING/TRANSPARENT).
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import sharp from "sharp";
import { CELL_PX, FRAME_PX, MPP } from "./grid.mjs";

const W = FRAME_PX;
const SIZE_MAP = { "1K": 1024, "2K": 2048, "4K": 4096, "8K": 8192 };
const IMAGE_TOKENS = { "1K": 1120, "2K": 1680, "4K": 3780, "8K": 11340 };
const FORBIDDEN_GEN_FIELDS = ["temperature", "topP", "topK", "seed", "maxOutputTokens", "responseMimeType"];

function patternRect(ox, oy, w = W, step = 1) {
  const b = Buffer.alloc(w * w * 3);
  for (let y = 0; y < w; y++) for (let x = 0; x < w; x++) {
    const X = ox + x * step, Y = oy + y * step, k = (y * w + x) * 3;
    const road = ((X % 300) + 300) % 300 < 14 || ((Y % 260) + 260) % 260 < 14;
    b[k] = road ? 160 : 110 + 70 * Math.sin(X / 41);
    b[k + 1] = road ? 160 : 130 + 60 * Math.cos(Y / 29);
    b[k + 2] = road ? 155 : 90 + 30 * Math.sin((X + Y) / 57);
  }
  return b;
}

export function pattern(i, j) {
  return patternRect(i * CELL_PX, j * CELL_PX, W, 1);
}

async function handleGeminiGenerateContent(reqBody) {
  const genCfg = reqBody.generationConfig || {};
  const imgCfg = genCfg.imageConfig || {};
  const parts = reqBody.contents?.[0]?.parts || [];

  for (const f of FORBIDDEN_GEN_FIELDS) {
    if (f in genCfg || f in reqBody) return { status: 400, msg: `Forbidden field ${f}` };
  }
  if (genCfg.thinkingConfig?.thinkingLevel && !["MINIMAL", "MEDIUM", "HIGH"].includes(genCfg.thinkingConfig.thinkingLevel)) {
    return { status: 400, msg: `Unsupported thinkingLevel ${genCfg.thinkingConfig.thinkingLevel}` };
  }

  const task = imgCfg.task || null;
  const resName = String(imgCfg.imageSize || "1K").toUpperCase();
  const targetW = SIZE_MAP[resName];
  if (!targetW) return { status: 400, msg: `Invalid imageSize ${imgCfg.imageSize}` };

  if (task === "UPSCALE") {
    if (parts.some((p) => typeof p.text === "string")) return { status: 400, msg: "UPSCALE must omit text prompt part" };
    if ("aspectRatio" in imgCfg) return { status: 400, msg: "UPSCALE must omit aspectRatio" };
    if (!["2K", "4K", "8K"].includes(resName)) return { status: 400, msg: `UPSCALE requires 2K/4K/8K, got ${resName}` };
  }

  const promptText = parts.map((p) => (typeof p.text === "string" ? p.text : "")).join(" ");
  const imgParts = parts.map((p) => p.inlineData || p.inline_data).filter((x) => x?.data);
  const maskIdx = parts.findIndex((p) => (p.imageMetadata || p.image_metadata)?.referenceType === "MASK");
  const baseIdx = parts.findIndex((p) => (p.imageMetadata || p.image_metadata)?.referenceType === "BASE_IMAGE");

  if (task === "SVG_LAYERING") {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${targetW} ${targetW}"><g id="base"><circle cx="${targetW / 2}" cy="${targetW / 2}" r="${Math.round(targetW / 4)}" fill="#249391" stroke="#3a2a20" stroke-width="6"/></g></svg>`;
    const thoughts = genCfg.thinkingConfig?.thinkingLevel ? 240 : 0;
    const promptTokens = imgParts.length * 1120 + 60;
    return {
      status: 200,
      payload: {
        candidates: [{ finishReason: "STOP", content: { parts: [{ text: svg }] } }],
        usageMetadata: { promptTokenCount: promptTokens, candidatesTokenCount: 180, ...(thoughts ? { thoughtsTokenCount: thoughts } : {}), totalTokenCount: promptTokens + 180 + thoughts },
      },
    };
  }

  const bg = imgCfg.background || null;
  if ("imageOutputOptions" in imgCfg) {
    return { status: 400, msg: "Unknown name \"imageOutputOptions\" at generation_config.image_config" };
  }

  const chosenIdx = process.env.MOCK_COPY_REF === "1" && imgParts[1] && task !== "UPSCALE" && maskIdx < 0 ? 1 : Math.max(0, baseIdx);
  const srcImg = imgParts[chosenIdx]?.data;
  if (!srcImg && task === "UPSCALE") return { status: 400, msg: "Missing input image" };

  const outDim = task === "UPSCALE" && resName === "4K" && srcImg
    ? await (async () => {
      const m = await sharp(Buffer.from(srcImg, "base64")).metadata();
      return m.width === 1792 && m.height === 1792 ? 3584 : targetW;
    })()
    : targetW;

  const { data, info } = srcImg
    ? await sharp(Buffer.from(srcImg, "base64")).removeAlpha().resize(outDim, outDim, { fit: "fill" }).raw().toBuffer({ resolveWithObject: true })
    : { data: patternRect(0, 0, outDim, 1), info: { width: outDim, height: outDim, channels: 3 } };

  if (maskIdx >= 0) {
    const maskData = (parts[maskIdx].inlineData || parts[maskIdx].inline_data).data;
    const mRaw = await sharp(Buffer.from(maskData, "base64")).removeAlpha().resize(outDim, outDim, { fit: "fill", kernel: "nearest" }).greyscale().raw().toBuffer();
    const cast = [0, 1, 2].map(() => 0.85 + Math.random() * 0.3);
    for (let p = 0, k = 0; p < mRaw.length; p++, k += 3) {
      if (mRaw[p] > 127) {
        data[k] = Math.min(255, Math.round(data[k] * cast[0]));
        data[k + 1] = Math.min(255, Math.round(data[k + 1] * cast[1]));
        data[k + 2] = Math.min(255, Math.round(data[k + 2] * cast[2]));
      } else {
        data[k] = data[k] > 2 ? data[k] - 2 : data[k] + 2;
      }
    }
  } else if (/surface normal map/i.test(promptText)) {
    for (let y = 0; y < outDim; y++) for (let x = 0; x < outDim; x++) {
      const k = (y * outDim + x) * 3;
      const onRoof = x >= outDim / 4 && x < (outDim * 3) / 4 && y >= outDim / 4 && y < outDim / 2;
      data[k] = onRoof ? 186 : 128;
      data[k + 1] = onRoof ? 96 : 128;
      data[k + 2] = 248;
    }
  } else if (/semantic segmentation|8-class/i.test(promptText)) {
    for (let y = 0; y < outDim; y++) for (let x = 0; x < outDim; x++) {
      const k = (y * outDim + x) * 3;
      if (x >= outDim / 4 && x < (outDim * 3) / 4 && y >= outDim / 4 && y < outDim / 2) {
        // Class 4 (TerracottaRoof) with moderate roughness, glass strip near center
        data[k] = 148; data[k + 1] = 160; data[k + 2] = x % 32 < 4 ? 220 : 20;
      } else if (x < outDim / 8) {
        // Class 3 (Forest vegetation)
        data[k] = 108; data[k + 1] = 200; data[k + 2] = 0;
      } else {
        // Class 0 (Ground / Street) with puddle band along y == outDim*0.75
        data[k] = 12; data[k + 1] = 90; data[k + 2] = Math.abs(y - outDim * 0.75) < 16 ? 210 : 10;
      }
    }
  } else if (/night scene|moonlit indigo/i.test(promptText)) {
    for (let y = 0; y < outDim; y++) for (let x = 0; x < outDim; x++) {
      const k = (y * outDim + x) * 3;
      const inLamp = Math.hypot(x - outDim * 0.35, y - outDim * 0.65) < outDim * 0.08;
      if (inLamp) {
        data[k] = 250; data[k + 1] = 186; data[k + 2] = 74;
      } else {
        // Dark shadow / moonlit ambient so shadow-safe extractor yields <= 2/255 residual outside lamps
        data[k] = Math.round(data[k] * 0.14);
        data[k + 1] = Math.round(data[k + 1] * 0.16);
        data[k + 2] = Math.min(255, Math.round(data[k + 2] * 0.24 + 8));
      }
    }
  } else if (task !== "UPSCALE" && bg !== "TRANSPARENT" && !/foreground layer/i.test(promptText)) {
    const cast = [0, 1, 2].map(() => 0.85 + Math.random() * 0.3);
    for (let k = 0; k < data.length; k++) data[k] = Math.min(255, Math.round(data[k] * cast[k % 3]));
  }

  if (process.env.MOCK_FAIL_GEOMETRY === "1") {
    for (let k = 0; k < data.length; k += 3) {
      const p = k / 3, x = p % outDim, y = Math.floor(p / outDim);
      const v = ((x >> 5) * 7 + (y >> 5) * 13 + Math.floor(Math.random() * 2)) % 5 * 50;
      data[k] = v; data[k + 1] = 255 - v; data[k + 2] = 128;
    }
  }

  let outBuf;
  let outMime = "image/jpeg";
  if (bg === "TRANSPARENT" || /foreground layer/i.test(promptText)) {
    const rgba = Buffer.alloc(outDim * outDim * 4);
    for (let y = 0; y < outDim; y++) for (let x = 0; x < outDim; x++) {
      const p = y * outDim + x, k = p * 3;
      const isSpire = Math.hypot(x - outDim * 0.3, y - outDim * 0.3) < outDim * 0.12;
      rgba[p * 4] = data[k];
      rgba[p * 4 + 1] = data[k + 1];
      rgba[p * 4 + 2] = data[k + 2];
      rgba[p * 4 + 3] = isSpire ? 255 : 0;
    }
    outBuf = await sharp(rgba, { raw: { width: outDim, height: outDim, channels: 4 } }).png().toBuffer();
    outMime = "image/png";
  } else if (task === "UPSCALE") {
    outBuf = await sharp(data, { raw: { width: info.width, height: info.height, channels: 3 } }).png().toBuffer();
    outMime = "image/png";
  } else {
    outBuf = await sharp(data, { raw: { width: info.width, height: info.height, channels: 3 } }).jpeg().toBuffer();
  }

  const imgTokens = IMAGE_TOKENS[resName] || 1120;
  const lvl = genCfg.thinkingConfig?.thinkingLevel;
  const thoughts = task === "UPSCALE" ? 0 : (lvl === "HIGH" ? 900 : lvl === "MEDIUM" ? 450 : lvl === "MINIMAL" ? 120 : 0);
  const promptTokens = imgParts.length * 1120 + (parts.some((p) => p.text) ? 100 : 0);
  return {
    status: 200,
    payload: {
      candidates: [{ finishReason: "STOP", content: { parts: [{ inlineData: { mimeType: outMime, data: outBuf.toString("base64") } }] } }],
      usageMetadata: {
        promptTokenCount: promptTokens,
        candidatesTokenCount: imgTokens,
        ...(thoughts ? { thoughtsTokenCount: thoughts } : {}),
        totalTokenCount: promptTokens + imgTokens + thoughts,
      },
    },
  };
}

export async function startRenderer({ requestCap, framePx = FRAME_PX }) {
  const counts = { requests: 0, rootRequests: 1, aborted: 0 };
  const filesStore = new Map();
  const jobsStore = new Map();
  let fileSeq = 0, jobSeq = 0;

  const server = http.createServer(async (req, res) => {
    const reqUrl = req.url || "/";
    if (reqUrl.startsWith("/upload/v1beta/files")) {
      const chunks = [];
      for await (const ch of req) chunks.push(ch);
      const raw = Buffer.concat(chunks).toString("utf8");
      const jsonlIdx = raw.indexOf("Content-Type: application/jsonl");
      let payload = raw;
      if (jsonlIdx >= 0) {
        const afterHdr = raw.slice(raw.indexOf("\r\n\r\n", jsonlIdx) + 4);
        const end = afterHdr.lastIndexOf("\r\n--");
        payload = (end >= 0 ? afterHdr.slice(0, end) : afterHdr).trim();
      }
      const name = `files/mock-in-${++fileSeq}`;
      filesStore.set(name, payload);
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ file: { name, uri: `https://mock/${name}`, mimeType: "application/jsonl", state: "ACTIVE" } }));
      return;
    }
    if (reqUrl.includes(":batchGenerateContent")) {
      let body = "";
      for await (const ch of req) body += ch;
      const reqBody = JSON.parse(body || "{}");
      const srcFile = reqBody.batch?.inputConfig?.fileName;
      const name = `batches/mock-job-${++jobSeq}`;
      jobsStore.set(name, { name, srcFile, polls: 0 });
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ name, state: "JOB_STATE_PENDING" }));
      return;
    }
    if (req.method === "GET" && reqUrl.startsWith("/v1beta/batches/")) {
      const name = reqUrl.slice("/v1beta/".length).split("?")[0];
      const job = jobsStore.get(name);
      if (!job) { res.writeHead(404); res.end("{}"); return; }
      job.polls++;
      if (job.polls < 2) {
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify({ name, state: "JOB_STATE_RUNNING" }));
        return;
      }
      const lines = (filesStore.get(job.srcFile) || "").split(/\r?\n/).filter(Boolean);
      const outLines = [];
      for (const l of lines) {
        const item = JSON.parse(l);
        const r = await handleGeminiGenerateContent(item.request);
        if (r.status === 200) outLines.push(JSON.stringify({ key: item.key, response: r.payload }));
        else outLines.push(JSON.stringify({ key: item.key, error: { code: r.status, message: r.msg } }));
      }
      const outFile = `files/mock-out-${jobSeq}`;
      filesStore.set(outFile, outLines.join("\n") + "\n");
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ name, state: "JOB_STATE_SUCCEEDED", dest: { fileName: outFile } }));
      return;
    }
    if (req.method === "GET" && reqUrl.startsWith("/download/v1beta/")) {
      const filePart = reqUrl.slice("/download/v1beta/".length).split(":download")[0];
      const txt = filesStore.get(filePart);
      if (txt == null) { res.writeHead(404); res.end(""); return; }
      res.writeHead(200, { "content-type": "application/jsonl" });
      res.end(txt);
      return;
    }

    let body = "";
    for await (const ch of req) body += ch;
    const reqBody = JSON.parse(body);
    if (reqUrl.includes(":generateContent")) {
      const r = await handleGeminiGenerateContent(reqBody);
      if (r.status !== 200) {
        res.writeHead(r.status, { "content-type": "application/json" });
        res.end(JSON.stringify({ error: { code: r.status, message: r.msg } }));
        return;
      }
      res.writeHead(200, { "content-type": "application/json", "x-request-id": `mock-gemini-${Date.now()}` });
      res.end(JSON.stringify(r.payload));
      return;
    }

    const src = reqBody.images ? (process.env.MOCK_COPY_REF === "1" && reqBody.images[1] ? reqBody.images[1] : reqBody.images[0]) : reqBody.image;
    const img = src.url.split(",")[1];
    const { data, info } = await sharp(Buffer.from(img, "base64")).removeAlpha().resize(W, W).raw().toBuffer({ resolveWithObject: true });
    const cast = [0, 1, 2].map(() => 0.85 + Math.random() * 0.3);
    for (let k = 0; k < data.length; k++) data[k] = Math.min(255, data[k] * cast[k % 3]);
    if (process.env.MOCK_FAIL_GEOMETRY === "1") {
      for (let k = 0; k < data.length; k += 3) { const p = k / 3, x = p % W, y = Math.floor(p / W), v = ((x >> 5) * 7 + (y >> 5) * 13 + Math.floor(Math.random() * 2)) % 5 * 50; data[k] = v; data[k + 1] = 255 - v; data[k + 2] = 128; }
    }
    const out = await sharp(data, { raw: { width: info.width, height: info.height, channels: 3 } }).jpeg().toBuffer();
    res.writeHead(200, { "content-type": "application/json", "x-request-id": `mock-${Date.now()}` });
    res.end(JSON.stringify({ data: [{ b64_json: out.toString("base64"), mime_type: "image/jpeg" }], usage: { cost_in_usd_ticks: 0 } }));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  let closed = false;
  return {
    counts,
    xaiBase: `http://127.0.0.1:${server.address().port}/v1`,
    geminiBase: `http://127.0.0.1:${server.address().port}`,
    async render(i, j, file, cam = null) {
      const isMacro = Boolean(cam && Math.abs(cam.frustumWidthM - 2048 * MPP) < 1e-6);
      const isBase = Boolean(cam && cam.frustumWidthM > 600);
      const outW = isMacro ? 2048 : framePx;
      counts.requests += isMacro ? 250 : 100;
      const ox = isMacro ? 2 * i * CELL_PX - 64 : isBase ? -57792 + i * 7168 - 512 + 512 : i * CELL_PX;
      const oy = isMacro ? 2 * j * CELL_PX - 64 : isBase ? -15680 + j * 7168 - 512 + 512 : j * CELL_PX;
      const step = isBase ? 8 : 1;
      await sharp(patternRect(ox, oy, outW, step), { raw: { width: outW, height: outW, channels: 3 } }).jpeg({ quality: 92 }).toFile(file);
      return {
        seconds: 0, googleRequests: isMacro ? 250 : 100, minGeometricErrorM: 2,
        incomplete: counts.requests > requestCap, overCap: false, timedOut: false,
      };
    },
    async close() { if (!closed) { closed = true; server.close(); } },
  };
}

/**
 * Free synthetic depth renderer (#68, PIPELINE_MOCK=1): emits lossless WebP frames matching the
 * canvas geometry of `pattern(i, j)` (streets at 2 m ground, building blocks 7-15 m tall, open
 * background = 0). No Google calls, zero RGB colour imagery.
 */
export async function startDepthRenderer({ requestCap }) {
  const counts = { requests: 0, rootRequests: 1, aborted: 0 };
  return {
    counts,
    async render(i, j, file, cam = null) {
      counts.requests += 80;
      const isBase = cam && cam.frustumWidthM > 512;
      const step = isBase ? 8 : 1;
      const ox = isBase ? -57792 + i * 7168 - 512 : i * CELL_PX - W / 2;
      const oy = isBase ? -15680 + j * 7168 - 512 : j * CELL_PX - W / 2;
      const buf = Buffer.alloc(W * W * 4);
      for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) {
        const X = ox + x * step, Y = oy + y * step, k = (y * W + x) * 4;
        const road = ((X % 300) + 300) % 300 < 14 || ((Y % 260) + 260) % 260 < 14;
        const onBlock = !road && (((X % 300) + 300) % 300 >= 40 && ((X % 300) + 300) % 300 < 180)
          && (((Y % 260) + 260) % 260 >= 36 && ((Y % 260) + 260) % 260 < 150);
        const zUp = onBlock ? 10.5 : 2.0;
        const q = Math.max(1, Math.min(4095, Math.round((zUp + 32.0) / 0.25) + 1));
        buf[k] = q >> 8;
        buf[k + 1] = q & 0xff;
        buf[k + 2] = 255;
        buf[k + 3] = 255;
      }
      fs.mkdirSync(path.dirname(file), { recursive: true });
      await sharp(buf, { raw: { width: W, height: W, channels: 4 } }).webp({ lossless: true, effort: 4 }).toFile(file);
      return {
        seconds: 0, googleRequests: 80, backgroundShare: 0,
        minGeometricErrorM: 2, incomplete: counts.requests > requestCap, overCap: false, timedOut: false,
      };
    },
    async close() {},
  };
}
