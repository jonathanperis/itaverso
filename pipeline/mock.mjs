// Free stand-ins for the paid services, used only by the CI self-test (PIPELINE_MOCK=1):
// a "renderer" that draws a synthetic pattern in canvas coordinates (so overlapping
// frames agree, like real renders) and a local fake of POST /v1/images/edits that
// returns the base with a random colour cast (like the model's run-to-run tone drift).
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import sharp from "sharp";
import { CELL_PX, FRAME_PX } from "./grid.mjs";

const W = FRAME_PX;
function pattern(i, j) {
  const b = Buffer.alloc(W * W * 3);
  for (let y = 0; y < W; y++) for (let x = 0; x < W; x++) {
    const X = i * CELL_PX + x, Y = j * CELL_PX + y, k = (y * W + x) * 3;
    const road = ((X % 300) + 300) % 300 < 14 || ((Y % 260) + 260) % 260 < 14;
    b[k] = road ? 160 : 110 + 70 * Math.sin(X / 41); b[k + 1] = road ? 160 : 130 + 60 * Math.cos(Y / 29); b[k + 2] = road ? 155 : 90 + 30 * Math.sin((X + Y) / 57);
  }
  return b;
}

export async function startRenderer({ requestCap }) {
  const counts = { requests: 0, rootRequests: 1, aborted: 0 };
  const server = http.createServer(async (req, res) => {
    let body = "";
    for await (const ch of req) body += ch;
    const reqBody = JSON.parse(body);
    const isGemini = (req.url || "").includes(":generateContent");
    // MOCK_COPY_REF=1: answer like the real model on open sea, by returning the reference.
    let img;
    if (isGemini) {
      const imgs = (reqBody.contents?.[0]?.parts || []).map((p) => p.inlineData || p.inline_data).filter((x) => x?.data);
      img = (process.env.MOCK_COPY_REF === "1" && imgs[1] ? imgs[1] : imgs[0]).data;
    } else {
      const src = reqBody.images ? (process.env.MOCK_COPY_REF === "1" && reqBody.images[1] ? reqBody.images[1] : reqBody.images[0]) : reqBody.image;
      img = src.url.split(",")[1];
    }
    const { data, info } = await sharp(Buffer.from(img, "base64")).removeAlpha().resize(W, W).raw().toBuffer({ resolveWithObject: true });
    const cast = [0, 1, 2].map(() => 0.85 + Math.random() * 0.3);
    for (let k = 0; k < data.length; k++) data[k] = Math.min(255, data[k] * cast[k % 3]);
    // MOCK_FAIL_GEOMETRY=1: answer with an unrelated drawing, so the geometry check fails
    // and every attempt of the cell is used (re-roll tests).
    if (process.env.MOCK_FAIL_GEOMETRY === "1") {
      for (let k = 0; k < data.length; k += 3) { const p = k / 3, x = p % W, y = Math.floor(p / W), v = ((x >> 5) * 7 + (y >> 5) * 13 + Math.floor(Math.random() * 2)) % 5 * 50; data[k] = v; data[k + 1] = 255 - v; data[k + 2] = 128; }
    }
    const out = await sharp(data, { raw: { width: info.width, height: info.height, channels: 3 } }).jpeg().toBuffer();
    if (isGemini) {
      res.writeHead(200, { "content-type": "application/json", "x-request-id": `mock-gemini-${Date.now()}` });
      res.end(JSON.stringify({
        candidates: [{ finishReason: "STOP", content: { parts: [{ inlineData: { mimeType: "image/jpeg", data: out.toString("base64") } }] } }],
        usageMetadata: { promptTokenCount: 100, candidatesTokenCount: 1120, totalTokenCount: 1220 },
      }));
      return;
    }
    res.writeHead(200, { "content-type": "application/json", "x-request-id": `mock-${Date.now()}` });
    res.end(JSON.stringify({ data: [{ b64_json: out.toString("base64"), mime_type: "image/jpeg" }], usage: { cost_in_usd_ticks: 0 } }));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  let closed = false;
  return {
    counts,
    xaiBase: `http://127.0.0.1:${server.address().port}/v1`,
    geminiBase: `http://127.0.0.1:${server.address().port}`,
    async render(i, j, file) {
      counts.requests += 100;
      await sharp(pattern(i, j), { raw: { width: W, height: W, channels: 3 } }).jpeg({ quality: 92 }).toFile(file);
      return { seconds: 0, googleRequests: 100, minGeometricErrorM: 2, incomplete: counts.requests > requestCap, overCap: false, timedOut: false };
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
