// Minimal S3 client for Cloudflare R2 (#142): AWS Signature Version 4, path-style URLs, and
// only the calls the source bucket sync needs (GET, PUT, HEAD, DELETE, ListObjectsV2, presigned
// GET). No dependencies, so it runs without `npm ci` (the Viewer workflow uses it that way).
//
// Credentials only ever go into the Authorization header or a presigned URL's signature; they
// are never logged. Errors name the method, the key and the HTTP status, nothing else.
import crypto from "node:crypto";

const sha256hex = (b) => crypto.createHash("sha256").update(b).digest("hex");
const hmac = (k, s) => crypto.createHmac("sha256", k).update(s).digest();
export const EMPTY_SHA256 = sha256hex("");

/** RFC 3986 encoding, as SigV4 wants it; `keepSlash` for object key paths. */
export function uriEncode(s, keepSlash = false) {
  const e = encodeURIComponent(s).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
  return keepSlash ? e.replace(/%2F/g, "/") : e;
}

const amzDate = (d) => d.toISOString().replace(/[-:]/g, "").replace(/\.\d{3}Z$/, "Z");

function signingKey(secret, day, region, service) {
  return hmac(hmac(hmac(hmac(`AWS4${secret}`, day), region), service), "aws4_request");
}

const canonicalQuery = (query) => Object.keys(query).sort()
  .map((k) => `${uriEncode(k)}=${uriEncode(String(query[k]))}`).join("&");

/**
 * SigV4 for one request. `headers` (lowercase names) must include host and x-amz-date; every
 * header given is signed. Returns the Authorization header value.
 */
export function authorization({ method, path, query = {}, headers, payloadHash, accessKeyId, secretAccessKey, region, service = "s3" }) {
  const names = Object.keys(headers).map((h) => h.toLowerCase()).sort();
  const lower = Object.fromEntries(Object.entries(headers).map(([k, v]) => [k.toLowerCase(), String(v).trim().replace(/\s+/g, " ")]));
  const signed = names.join(";");
  const creq = [method, path, canonicalQuery(query), names.map((n) => `${n}:${lower[n]}\n`).join(""), signed, payloadHash].join("\n");
  const date = lower["x-amz-date"], day = date.slice(0, 8);
  const scope = `${day}/${region}/${service}/aws4_request`;
  const sts = ["AWS4-HMAC-SHA256", date, scope, sha256hex(creq)].join("\n");
  const sig = crypto.createHmac("sha256", signingKey(secretAccessKey, day, region, service)).update(sts).digest("hex");
  return `AWS4-HMAC-SHA256 Credential=${accessKeyId}/${scope}, SignedHeaders=${signed}, Signature=${sig}`;
}

const xmlText = (s) => s.replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
const tag = (xml, name) => { const m = xml.match(new RegExp(`<${name}>([\\s\\S]*?)</${name}>`)); return m ? xmlText(m[1]) : null; };
/** ETag without quotes (for a single-part upload it is the MD5 of the body, in hex). */
export const cleanEtag = (e) => (e || "").replace(/^W\//, "").replace(/"/g, "");

export class S3Error extends Error {
  constructor(method, key, status, code) { super(`S3 ${method} ${key}: HTTP ${status}${code ? ` ${code}` : ""}`); this.status = status; this.code = code; }
}

export class S3Client {
  /** endpoint like https://<account>.r2.cloudflarestorage.com; region "auto" for R2. */
  constructor({ endpoint, bucket, accessKeyId, secretAccessKey, region = "auto", retries = 4, fetchImpl = globalThis.fetch, now = () => new Date() }) {
    if (!endpoint || !bucket || !accessKeyId || !secretAccessKey) throw new Error("S3Client: endpoint, bucket and credentials are required");
    this.endpoint = endpoint.replace(/\/+$/, ""); this.bucket = bucket;
    this.creds = { accessKeyId, secretAccessKey }; this.region = region;
    this.retries = retries; this.fetch = fetchImpl; this.now = now;
    this.host = new URL(this.endpoint).host;
  }
  _path(key) { return `/${uriEncode(this.bucket)}${key === "" ? "" : `/${uriEncode(key, true)}`}`; }

  async _req(method, key, { query = {}, body = null, headers = {}, okStatus = [200] } = {}) {
    const payloadHash = body ? sha256hex(body) : EMPTY_SHA256;
    const path = this._path(key);
    const qs = canonicalQuery(query);
    const url = `${this.endpoint}${path}${qs ? `?${qs}` : ""}`;
    let last;
    for (let attempt = 0; attempt <= this.retries; attempt++) {
      if (attempt) await new Promise((r) => setTimeout(r, Math.min(8000, 250 * 2 ** attempt)));
      const h = { host: this.host, "x-amz-date": amzDate(this.now()), "x-amz-content-sha256": payloadHash, ...headers };
      if (body) h["content-length"] = String(body.length);
      const auth = authorization({ method, path, query, headers: h, payloadHash, region: this.region, ...this.creds });
      const { host, ...send } = h; // fetch sets host itself
      let res;
      try {
        res = await this.fetch(url, { method, headers: { ...send, authorization: auth }, body: body ?? undefined });
      } catch (e) { last = new Error(`S3 ${method} ${key}: ${e.code || e.name || "network error"}`); continue; }
      if (okStatus.includes(res.status)) return res;
      const text = await res.text().catch(() => "");
      last = new S3Error(method, key || "/", res.status, tag(text, "Code"));
      // 4xx other than throttling are final
      if (res.status < 500 && res.status !== 429 && res.status !== 408) throw last;
    }
    throw last;
  }

  /** Object bytes, or null when the key does not exist. */
  async get(key) {
    // _req retries up to the response headers; a connection cut while the body streams ("terminated") retries here
    for (let attempt = 0; ; attempt++) {
      const res = await this._req("GET", key, { okStatus: [200, 404] });
      if (res.status === 404) { await res.arrayBuffer().catch(() => null); return null; }
      try { return Buffer.from(await res.arrayBuffer()); } catch (e) {
        if (attempt >= this.retries) throw new Error(`S3 GET ${key}: body ${e.code || e.name || "read error"}`);
        await new Promise((r) => setTimeout(r, Math.min(8000, 250 * 2 ** attempt)));
      }
    }
  }
  /** { size, etag, meta } or null. */
  async head(key) {
    const res = await this._req("HEAD", key, { okStatus: [200, 404] });
    if (res.status === 404) return null;
    const meta = {};
    for (const [k, v] of res.headers) if (k.startsWith("x-amz-meta-")) meta[k.slice(11)] = v;
    return { size: Number(res.headers.get("content-length")), etag: cleanEtag(res.headers.get("etag")), meta };
  }
  /** Uploads body (a Buffer); returns the ETag without quotes. */
  async put(key, body, { contentType = "application/octet-stream", meta = {} } = {}) {
    const headers = { "content-type": contentType };
    for (const [k, v] of Object.entries(meta)) headers[`x-amz-meta-${k.toLowerCase()}`] = String(v);
    const res = await this._req("PUT", key, { body, headers });
    await res.arrayBuffer().catch(() => null);
    return cleanEtag(res.headers.get("etag"));
  }
  async del(key) {
    const res = await this._req("DELETE", key, { okStatus: [200, 204, 404] });
    await res.arrayBuffer().catch(() => null);
  }
  /** Every object under prefix: [{ key, size, etag }]. */
  async list(prefix) {
    const out = [];
    let token = null;
    do {
      const query = { "list-type": "2", prefix, "max-keys": "1000" };
      if (token) query["continuation-token"] = token;
      const xml = await (await this._req("GET", "", { query })).text();
      for (const m of xml.matchAll(/<Contents>([\s\S]*?)<\/Contents>/g)) {
        out.push({ key: tag(m[1], "Key"), size: Number(tag(m[1], "Size")), etag: cleanEtag(tag(m[1], "ETag")) });
      }
      token = tag(xml, "IsTruncated") === "true" ? tag(xml, "NextContinuationToken") : null;
    } while (token);
    return out;
  }
  /** A presigned GET URL (default 1 h). It grants read access to that one object until it expires. */
  presign(key, expires = 3600) {
    return presignGet({ endpoint: this.endpoint, host: this.host, path: this._path(key), region: this.region, date: this.now(), expires, ...this.creds });
  }
}

/** Presigned GET (SigV4 query form: only host is signed, the payload is UNSIGNED-PAYLOAD). */
export function presignGet({ endpoint, host, path, accessKeyId, secretAccessKey, region, date, expires = 3600 }) {
  const d = amzDate(date), day = d.slice(0, 8), scope = `${day}/${region}/s3/aws4_request`;
  const query = {
    "X-Amz-Algorithm": "AWS4-HMAC-SHA256", "X-Amz-Credential": `${accessKeyId}/${scope}`,
    "X-Amz-Date": d, "X-Amz-Expires": String(expires), "X-Amz-SignedHeaders": "host",
  };
  const creq = ["GET", path, canonicalQuery(query), `host:${host}\n`, "host", "UNSIGNED-PAYLOAD"].join("\n");
  const sts = ["AWS4-HMAC-SHA256", d, scope, sha256hex(creq)].join("\n");
  const sig = crypto.createHmac("sha256", signingKey(secretAccessKey, day, region, "s3")).update(sts).digest("hex");
  return `${endpoint}${path}?${canonicalQuery(query)}&X-Amz-Signature=${sig}`;
}

/** Client from the workflow environment (R2_ACCOUNT_ID or R2_SOURCE_ENDPOINT, the source keys, R2_SOURCE_BUCKET). */
export function clientFromEnv(env = process.env) {
  const endpoint = env.R2_SOURCE_ENDPOINT || (env.R2_ACCOUNT_ID ? `https://${env.R2_ACCOUNT_ID}.r2.cloudflarestorage.com` : "");
  const missing = [
    !endpoint && "R2_ACCOUNT_ID (or R2_SOURCE_ENDPOINT)",
    !env.R2_SOURCE_BUCKET && "R2_SOURCE_BUCKET",
    !env.R2_SOURCE_ACCESS_KEY_ID && "R2_SOURCE_ACCESS_KEY_ID",
    !env.R2_SOURCE_SECRET_ACCESS_KEY && "R2_SOURCE_SECRET_ACCESS_KEY",
  ].filter(Boolean);
  if (missing.length) throw new Error(`source bucket not configured: ${missing.join(", ")} empty`);
  return new S3Client({ endpoint, bucket: env.R2_SOURCE_BUCKET, accessKeyId: env.R2_SOURCE_ACCESS_KEY_ID, secretAccessKey: env.R2_SOURCE_SECRET_ACCESS_KEY });
}
