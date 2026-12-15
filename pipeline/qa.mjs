// Manual QA (#38, ADR-003 section 5). Free: stylized tiles, stitched cores and OSM only;
// no raw renders, no paid calls.
//
//   node qa.mjs sheet   contact sheet per area (tiles/qa/<area>.jpg) and tiles/qa/README.md:
//                       cells that need review first (rejected, flagged, re-rolled and not
//                       yet reviewed), each with its stitched neighbourhood, the same with
//                       an OpenStreetMap overlay, and its kept candidates; then the rest.
//   node qa.mjs mark    record accept / reject marks in the ledger and the tracker.
//                       Env: QA_CELLS ("x-7_y-1 x-8_y-1"), QA_MARK (accept | reject),
//                       QA_NOTE (optional), QA_PICK (optional, one candidate per cell: files in
//                       <area>/history/ that becomes the cell's tile; the current tile
//                       moves to history, so nothing is lost).
// Reads and writes TILES_DIR/tiles (the `tiles` branch metadata plus the images pulled from the
// private source bucket, pipeline/sourcesync.mjs).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { CELL_PX, lonlatToPx, cellId } from "./grid.mjs";
import { loadCells, buildOrder } from "./order.mjs";
import { writeCoverage, loadRuns, readLedger as ledgerRows, rerollCounts, rerollMax, loadRerollApprovals } from "./coverage.mjs";
const REROLL_APPROVALS = loadRerollApprovals();
import { defaultThreads } from "./seapool.mjs";
import { codeHash, sha256 } from "./stitchcache.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const TILES_DIR = path.resolve(process.env.TILES_DIR || path.join(here, "..", "tiles-out"));
const T = path.join(TILES_DIR, "tiles");
const cellsDef = loadCells();
const order = buildOrder(cellsDef);
const byId = new Map(order.map((c) => [c.id, c]));
const covPath = path.join(T, "coverage.json");
const RUN = process.env.GITHUB_RUN_ID ? `${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT || 1}` : `local-${Date.now()}`;
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

/** History candidate name: <cell>__<prompt version>__<run id>[__a<attempt>][__dup<n>].webp */
export function parseCandidate(name) {
  const m = /^(x-?\d+_y-?\d+)__(.+?)__([0-9a-z-]+?)(?:__a(\d+))?(?:__dup\d+)?\.webp$/.exec(name);
  return m ? { cell: m[1], prompt_version: m[2], run_id: m[3], attempt: m[4] ? Number(m[4]) : null } : null;
}

const readLedger = () => ledgerRows(T);

// ---------------- mark ----------------
export function mark({ cells, markValue, note = "", pick = "" }) {
  if (!["accept", "reject"].includes(markValue)) throw new Error("QA_MARK must be accept or reject");
  if (!cells.length) throw new Error("QA_CELLS is empty");
  // QA_PICK: one candidate file per cell (space separated), each matched to its cell by the
  // cell id in its name; a single name with a single cell works as before
  const picks = new Map();
  for (const f of String(pick).split(/[\s,]+/).filter(Boolean)) {
    const p = parseCandidate(path.basename(f));
    if (!p) throw new Error(`QA_PICK: ${f} is not a candidate file name`);
    if (picks.has(p.cell)) throw new Error(`QA_PICK: two candidates for ${p.cell}`);
    picks.set(p.cell, path.basename(f));
  }
  for (const c of picks.keys()) if (!cells.includes(c)) throw new Error(`QA_PICK: ${c} is not in QA_CELLS`);
  const cov = JSON.parse(fs.readFileSync(covPath, "utf8"));
  const ledger = readLedger();
  for (const id of cells) {
    const s = cov.cells[id];
    if (!s?.file) throw new Error(`${id}: no tile to review`);
    let picked = null;
    const pickOne = picks.get(id);
    if (pickOne) {
      const pick = pickOne;
      const p = parseCandidate(path.basename(pick));
      const src = path.join(T, s.area, "history", path.basename(pick));
      if (!p || p.cell !== id || !fs.existsSync(src)) throw new Error(`${id}: ${pick} is not a kept candidate of this cell`);
      // the current tile goes to history under its own name, the pick takes its place
      let back = path.join(T, s.area, "history", `${id}__${s.prompt_version}__${s.run_id}${s.attempt ? `__a${s.attempt}` : ""}.webp`);
      if (fs.existsSync(back)) back = back.replace(/\.webp$/, `__dup${Date.now()}.webp`);
      fs.renameSync(path.join(T, s.file), back);
      fs.renameSync(src, path.join(T, s.file));
      const sel = ledger.find((r) => r.kind === "selected" && r.run_id === p.run_id && r.cell === id);
      const attempt = p.attempt ?? sel?.attempt ?? null;
      const chk = ledger.find((r) => r.kind === "checks" && r.run_id === p.run_id && r.cell === id && r.attempt === attempt);
      const call = ledger.find((r) => r.kind === "call" && r.run_id === p.run_id && r.cell === id && r.attempt === attempt);
      Object.assign(s, {
        prompt_version: p.prompt_version, run_id: p.run_id, attempt,
        prompt_sha256: call?.prompt_sha256 ?? s.prompt_sha256, reference_sha256: call?.reference_sha256 ?? null, request_id: call?.request_id ?? null,
        checks: chk?.checks ?? null, reasons: chk?.reasons ?? [], picked_from: `${s.area}/history/${path.basename(pick)}`,
      });
      picked = { from: path.basename(pick), previous_to: path.relative(T, back) };
    }
    s.status = markValue === "accept" ? "done" : "flagged";
    s.review = { mark: markValue, note, ts: new Date().toISOString(), qa_run: RUN, ...(picked ? { picked: picked.from } : {}) };
    s.updated = s.review.ts;
    fs.appendFileSync(path.join(T, "ledger.jsonl"), JSON.stringify({
      kind: "qa", ts: s.review.ts, run_id: RUN, cell: id, area: s.area, phase: byId.get(id)?.phase, mark: markValue, note,
      file: s.file, prompt_version: s.prompt_version, tile_run_id: s.run_id, attempt: s.attempt ?? null, ...(picked ? { picked } : {}),
    }) + "\n");
    console.log(`${id}: ${markValue}${picked ? `, picked ${picked.from}` : ""}${note ? ` (${note})` : ""}`);
  }
  writeCoverage({ T, state: cov, cellsDef, order, runs: loadRuns(T) });
}

// ---------------- OSM overlay ----------------
const OSM_BUCKET_PX = 1024;
let osmCache = null;
function osm() {
  if (osmCache) return osmCache;
  const lines = [];
  const buckets = new Map();
  for (const f of ["overpass1.json", "overpass2.json"]) {
    const p = path.join(here, "..", "tools", "grid", "cache", f);
    if (!fs.existsSync(p)) continue;
    for (const e of JSON.parse(fs.readFileSync(p, "utf8")).elements) {
      if (e.type !== "way" || !e.geometry) continue;
      const t = e.tags || {};
      const kind = t.natural === "coastline" ? "coast" : t.waterway === "river" ? "river" : t.highway ? "road" : t.landuse === "residential" ? "residential" : null;
      if (!kind) continue;
      const pts = e.geometry.map((g) => lonlatToPx(g.lon, g.lat, 0));
      let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
      for (const [x, y] of pts) { if (x < minX) minX = x; if (y < minY) minY = y; if (x > maxX) maxX = x; if (y > maxY) maxY = y; }
      const item = { idx: lines.length, kind, pts, minX, minY, maxX, maxY };
      lines.push(item);
      const bx0 = Math.floor(minX / OSM_BUCKET_PX), bx1 = Math.floor(maxX / OSM_BUCKET_PX);
      const by0 = Math.floor(minY / OSM_BUCKET_PX), by1 = Math.floor(maxY / OSM_BUCKET_PX);
      for (let by = by0; by <= by1; by++) for (let bx = bx0; bx <= bx1; bx++) {
        const key = `${bx},${by}`;
        let arr = buckets.get(key);
        if (!arr) { arr = []; buckets.set(key, arr); }
        arr.push(item);
      }
    }
  }
  return (osmCache = { lines, buckets });
}
const OSM_STYLE = { coast: "#00e5ff", river: "#2979ff", road: "#ffb300", residential: "#ff4081" };

/** SVG overlay for a canvas window [x0, x0 + size) x [y0, y0 + size) drawn at `scale`. */
function osmSvg(x0, y0, size, scale) {
  const S = Math.round(size * scale);
  const { buckets } = osm();
  const bx0 = Math.floor(x0 / OSM_BUCKET_PX), bx1 = Math.floor((x0 + size) / OSM_BUCKET_PX);
  const by0 = Math.floor(y0 / OSM_BUCKET_PX), by1 = Math.floor((y0 + size) / OSM_BUCKET_PX);
  const seen = new Set();
  const hits = [];
  for (let by = by0; by <= by1; by++) for (let bx = bx0; bx <= bx1; bx++) {
    const arr = buckets.get(`${bx},${by}`);
    if (!arr) continue;
    for (const l of arr) {
      if (seen.has(l.idx)) continue;
      seen.add(l.idx);
      if (l.maxX < x0 || l.minX > x0 + size || l.maxY < y0 || l.minY > y0 + size) continue;
      hits.push(l);
    }
  }
  hits.sort((a, b) => a.idx - b.idx);
  const parts = hits.map((l) => {
    const pts = l.pts.map(([x, y]) => `${((x - x0) * scale).toFixed(1)},${((y - y0) * scale).toFixed(1)}`).join(" ");
    return `<polyline fill="none" stroke="${OSM_STYLE[l.kind]}" stroke-width="${l.kind === "residential" ? 1.2 : 2}" ${l.kind === "residential" ? 'stroke-dasharray="4 3"' : ""} points="${pts}"/>`;
  });
  return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${S}" height="${S}">${parts.join("")}</svg>`);
}

function blitRgb(dst, dstW, src, srcW, srcH, left, top) {
  const rowBytes = srcW * 3;
  for (let y = 0; y < srcH; y++) {
    src.copy(dst, ((top + y) * dstW + left) * 3, y * rowBytes, (y + 1) * rowBytes);
  }
}

// ---------------- sheet ----------------
const CTX = 160; // px of neighbours around the core
async function neighbourhood(id, index, scale) {
  const [i, j] = [byId.get(id).i, byId.get(id).j];
  const size = CELL_PX + 2 * CTX, S = Math.round(size * scale);
  const x0 = i * CELL_PX - CELL_PX / 2 - CTX, y0 = j * CELL_PX - CELL_PX / 2 - CTX;
  const jobs = [];
  for (let dj = -1; dj <= 1; dj++) for (let di = -1; di <= 1; di++) {
    const e = index.cells[cellId(i + di, j + dj)];
    if (!e) continue;
    const f = path.join(T, "stitched", e.file);
    if (!fs.existsSync(f)) continue;
    // the part of this core inside the window
    const cx0 = (i + di) * CELL_PX - CELL_PX / 2, cy0 = (j + dj) * CELL_PX - CELL_PX / 2;
    const ax = Math.max(x0, cx0), ay = Math.max(y0, cy0), bx = Math.min(x0 + size, cx0 + CELL_PX), by = Math.min(y0 + size, cy0 + CELL_PX);
    if (bx <= ax || by <= ay) continue;
    const L = Math.round((ax - x0) * scale), Tp = Math.round((ay - y0) * scale);
    const Wd = Math.round((bx - x0) * scale) - L, Ht = Math.round((by - y0) * scale) - Tp;
    if (Wd <= 0 || Ht <= 0) continue;
    jobs.push({ f, left: ax - cx0, top: ay - cy0, width: bx - ax, height: by - ay, Wd, Ht, L, Tp });
  }
  const baseBuf = Buffer.alloc(S * S * 3, 60);
  const tiles = await Promise.all(jobs.map((jb) =>
    sharp(jb.f).extract({ left: jb.left, top: jb.top, width: jb.width, height: jb.height }).removeAlpha().resize(jb.Wd, jb.Ht, { fit: "fill" }).raw().toBuffer()
  ));
  tiles.forEach((buf, k) => blitRgb(baseBuf, S, buf, jobs[k].Wd, jobs[k].Ht, jobs[k].L, jobs[k].Tp));
  const c0 = Math.round(CTX * scale), c1 = Math.round((CTX + CELL_PX) * scale);
  const frame = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${S}" height="${S}"><rect x="${c0}" y="${c0}" width="${c1 - c0}" height="${c1 - c0}" fill="none" stroke="#fff" stroke-width="2" stroke-dasharray="6 4"/></svg>`);
  const osmOverlay = osmSvg(x0, y0, size, scale);
  const [baseRaw, overlayRaw] = await Promise.all([
    sharp(baseBuf, { raw: { width: S, height: S, channels: 3 } }).composite([{ input: frame, left: 0, top: 0 }]).removeAlpha().raw().toBuffer(),
    sharp(baseBuf, { raw: { width: S, height: S, channels: 3 } }).composite([{ input: frame, left: 0, top: 0 }, { input: osmOverlay, left: 0, top: 0 }]).removeAlpha().raw().toBuffer(),
  ]);
  return { baseRaw, overlayRaw, S };
}

const labelInner = (x, y, w, h, lines, bg = "#1f1f1f", op = 1) =>
  `<svg x="${x}" y="${y}" width="${w}" height="${h}"><rect width="100%" height="100%" fill="${bg}" fill-opacity="${op}"/>${lines.map((t, k) => `<text x="6" y="${16 + k * 17}" font-family="DejaVu Sans, Arial, sans-serif" font-size="${k ? 12 : 14}" fill="${op === 0 ? "#222" : k ? "#ddd" : "#fff"}">${esc(t)}</text>`).join("")}</svg>`;

function needsReview(s) {
  if (s.review?.mark === "reject") return 0;
  if (s.status === "flagged" && !s.review) return 1;
  if (!s.review && (s.rerolls || 0) > 0) return 2;
  return 9;
}

// A JPEG is at most 65,500 px tall: an area with more cells than fit goes on several pages,
// cut only at the start of a row (`breaks`, ascending), so no cell is split.
export const SHEET_MAX_PX = 60000;
export function sheetPages(breaks, height, max = SHEET_MAX_PX) {
  const pages = [];
  let top = 0;
  while (height - top > max) {
    const cut = breaks.filter((b) => b > top && b - top <= max).pop();
    if (cut === undefined) throw new Error(`no row break within ${max} px of ${top}`);
    pages.push({ top, bottom: cut });
    top = cut;
  }
  pages.push({ top, bottom: height });
  return pages;
}

export async function sheet() {
  const cov = JSON.parse(fs.readFileSync(covPath, "utf8"));
  const indexPath = path.join(T, "stitched", "index.json");
  if (!fs.existsSync(indexPath)) throw new Error("run stitch.mjs first");
  const index = JSON.parse(fs.readFileSync(indexPath, "utf8"));
  // re-roll counts from the ledger, the same numbers the cap in generate.mjs uses
  const rr = rerollCounts(readLedger());
  for (const [id, s] of Object.entries(cov.cells)) s.rerolls = rr.get(`${id}|${byId.get(id)?.phase}`) || 0;
  fs.mkdirSync(path.join(T, "qa"), { recursive: true });
  // incremental (#125): an area's sheet is redrawn only when one of its inputs changed (its
  // cells' tracker entries, their stitched cores and those of the review neighbourhoods,
  // the kept candidates, the QA code and the OSM overlay); hashes in qa/sheets.json
  const qaCode = codeHash(["qa.mjs", "grid.mjs", "coverage.mjs", "reroll-approvals.json", ...["overpass1.json", "overpass2.json"].map((f) => `../tools/grid/cache/${f}`).filter((f) => fs.existsSync(path.join(here, f)))]);
  const sheetsPath = path.join(T, "qa", "sheets.json");
  let prevSheets = null;
  try { prevSheets = JSON.parse(fs.readFileSync(sheetsPath, "utf8")); } catch { /* first sheet */ }
  const full = ["1", "true"].includes(String(process.env.FULL_STITCH || "").toLowerCase());
  const sheets = { code: qaCode, areas: {} };
  const coreOf = (id) => index.cells[id] ? index.cells[id].core_raw_sha256 ?? index.cells[id].file : null;
  const histOf = (c) => { const d = path.join(T, c.area, "history"); return fs.existsSync(d) ? fs.readdirSync(d).filter((f) => f.startsWith(`${c.id}__`)).sort() : []; };
  const md = ["# Manual QA (#38)", "",
    `Updated ${new Date().toISOString()}. Stylized tiles, stitched cores and OpenStreetMap only (ADR-003 section 5); raw renders are never shown.`, "",
    "Each sheet lists the cells that need review first (rejected, flagged, or re-rolled and not reviewed yet): the stitched cell with 40 m of its neighbours (dashed square = the cell), the same with an OSM overlay (cyan coastline, blue river, orange main road, pink dashed residential areas), and the kept candidates. All other cells follow as small thumbnails.", "",
    "**Mark a cell:** run the `Stitch tiles and QA (free)` workflow with `cells`, `mark` (accept or reject), an optional `note`, and optionally `pick` (a candidate file name below) to make that candidate the tile.",
    "**Re-roll a cell:** run `Generate tiles [paid]` with `cells`, a `prompt_version` and `attempts_per_cell`. At most 3 manual re-rolls per cell per phase, plus owner-approved extras in `pipeline/reroll-approvals.json`; every candidate is kept until one is picked.", ""];
  for (const a of cellsDef.areas) {
    const cells = order.filter((c) => c.area === a.key && cov.cells[c.id]?.file && index.cells[c.id]);
    if (!cells.length) continue;
    const review = cells.filter((c) => needsReview(cov.cells[c.id]) < 9).sort((p, q) => needsReview(cov.cells[p.id]) - needsReview(cov.cells[q.id]) || p.rank - q.rank);
    const rest = cells.filter((c) => needsReview(cov.cells[c.id]) === 9);
    const hash = sha256(JSON.stringify([qaCode, a.key, cells.map((c) => [c.id, cov.cells[c.id], coreOf(c.id)]),
      review.map((c) => [c.id, [-1, 0, 1].flatMap((dj) => [-1, 0, 1].map((di) => coreOf(cellId(c.i + di, c.j + dj)))), histOf(c)])]));
    sheets.areas[a.key] = hash;
    const draw = full || prevSheets?.areas?.[a.key] !== hash || !fs.existsSync(path.join(T, "qa", `${a.key}.jpg`));
    const labels = [], thumbJobs = [], reviewJobs = [];
    const P = 304, scale = P / (CELL_PX + 2 * CTX), HEAD = 58, TH = 150, GAP = 12, ENTRY_W = 3 * P + 2 * 4, PER_ROW = 2;
    const W = PER_ROW * ENTRY_W + (PER_ROW + 1) * GAP;
    let y = GAP;
    labels.push({ left: GAP, top: y, w: W - 2 * GAP, h: 26, lines: [`${a.name} (${a.key}): ${review.length} to review, ${rest.length} other cells`], bg: "#000", op: 0 });
    y += 30;
    const breaks = [];
    // the sheets live in the private source bucket (#142), not on the branch: a presigned link opens one
    md.push(`## ${a.name} (\`${a.key}\`)`, "", `Contact sheet: \`qa/${a.key}.jpg\` (a tall area continues in \`qa/${a.key}-2.jpg\` and so on) in the private source bucket; open it with \`node pipeline/sourcesync.mjs presign qa/${a.key}.jpg\` (docs/source-bucket.md).`, "");
    if (review.length) md.push("| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |", "|---|---|---|---|---|---|---|");
    for (let k = 0; k < review.length; k++) {
      const c = review[k], s = cov.cells[c.id];
      const x = GAP + (k % PER_ROW) * (ENTRY_W + GAP);
      if (k && k % PER_ROW === 0) y += HEAD + P + GAP;
      if (k % PER_ROW === 0) breaks.push(y);
      const histDir = path.join(T, c.area, "history");
      const hist = fs.existsSync(histDir) ? fs.readdirSync(histDir).filter((f) => f.startsWith(`${c.id}__`)).sort().reverse() : [];
      const cands = [{ name: "current", file: path.join(T, s.file) }, ...hist.slice(0, 3).map((h) => ({ name: h.replace(`${c.id}__`, "").replace(".webp", ""), file: path.join(histDir, h) }))];
      labels.push({ left: x, top: y, w: ENTRY_W, h: HEAD, lines: [
        `${c.id}  ${s.status.toUpperCase()}${s.review ? `, ${s.review.mark}ed` : ""}  [${(s.reasons || []).join(", ") || "no check failed"}]`,
        `${s.model || ""} ${s.prompt_version || ""}, ${s.attempts ?? "?"} attempt(s), ${s.rerolls || 0} manual re-roll(s) of ${rerollMax(REROLL_APPROVALS, c.id, c.phase)}`,
        `${s.review?.note ? `note: ${s.review.note}` : `left: stitched neighbourhood; middle: OSM overlay; right: current + ${Math.min(3, hist.length)} kept`}`,
      ], bg: "#1f1f1f", op: 1 });
      if (draw) reviewJobs.push({ id: c.id, left: x, top: y + HEAD });
      for (let q = 0; draw && q < cands.length; q++) {
        const tx = x + 2 * (P + 4) + (q % 2) * (TH + 4), ty = y + HEAD + Math.floor(q / 2) * (TH + 4);
        thumbJobs.push({ file: cands[q].file, size: TH, left: tx, top: ty });
        labels.push({ left: tx, top: ty + TH - 18, w: TH, h: 18, lines: [cands[q].name.slice(0, 26)], bg: "#000", op: 0.65 });
      }
      md.push(`| ${c.id} | ${s.status} | ${(s.reasons || []).join(", ") || "-"} | ${s.prompt_version || "-"} | ${s.rerolls || 0} of ${rerollMax(REROLL_APPROVALS, c.id, c.phase)} | ${s.review ? `${s.review.mark}${s.review.note ? `: ${s.review.note}` : ""}` : "not reviewed"} | ${hist.map((h) => `\`${h}\``).join("<br>") || "-"} |`);
    }
    if (review.length) y += HEAD + P + GAP;
    md.push("");
    // the rest: small stitched thumbnails in tile order
    const RT = 150, perRow = Math.floor((W - GAP) / (RT + 6));
    for (let k = 0; draw && k < rest.length; k++) {
      const c = rest[k], s = cov.cells[c.id];
      const x = GAP + (k % perRow) * (RT + 6), ty = y + Math.floor(k / perRow) * (RT + 6);
      if (k % perRow === 0) breaks.push(ty);
      thumbJobs.push({ file: path.join(T, "stitched", index.cells[c.id].file), size: RT, left: x, top: ty });
      labels.push({ left: x, top: ty + RT - 18, w: RT, h: 18, lines: [`${c.id}${s.review?.mark === "accept" ? " (accepted)" : ""}`], bg: "#000", op: 0.65 });
    }
    y += Math.ceil(rest.length / perRow) * (RT + 6) + GAP;
    if (!draw) { console.log(`qa/${a.key}.jpg: unchanged`); continue; }
    const pages = sheetPages(breaks, y);
    const conc = Math.max(4, Math.min(12, defaultThreads() * 2));
    for (let n = 0; n < pages.length; n++) {
      const { top, bottom } = pages[n], pageH = bottom - top, name = `${a.key}${n ? `-${n + 1}` : ""}.jpg`;
      const pageBuf = Buffer.alloc(W * pageH * 3, Buffer.from([245, 243, 238]));
      const pageRevs = reviewJobs.filter((r) => r.top >= top && r.top < bottom);
      let rIdx = 0;
      await Promise.all(Array.from({ length: Math.min(4, pageRevs.length) }, async () => {
        while (rIdx < pageRevs.length) {
          const rj = pageRevs[rIdx++];
          const nb = await neighbourhood(rj.id, index, scale);
          blitRgb(pageBuf, W, nb.baseRaw, nb.S, nb.S, rj.left, rj.top - top);
          blitRgb(pageBuf, W, nb.overlayRaw, nb.S, nb.S, rj.left + P + 4, rj.top - top);
        }
      }));
      const pageThumbs = thumbJobs.filter((t) => t.top >= top && t.top < bottom);
      let tIdx = 0;
      await Promise.all(Array.from({ length: Math.min(conc, pageThumbs.length) }, async () => {
        while (tIdx < pageThumbs.length) {
          const tj = pageThumbs[tIdx++];
          const raw = await sharp(tj.file).removeAlpha().resize(tj.size, tj.size).raw().toBuffer();
          blitRgb(pageBuf, W, raw, tj.size, tj.size, tj.left, tj.top - top);
        }
      }));
      const pageLabels = labels.filter((l) => l.top >= top && l.top < bottom);
      let img = sharp(pageBuf, { raw: { width: W, height: pageH, channels: 3 } });
      if (pageLabels.length) {
        const svg = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${pageH}">${pageLabels.map((l) => labelInner(l.left, l.top - top, l.w, l.h, l.lines, l.bg, l.op)).join("")}</svg>`);
        img = img.composite([{ input: svg, left: 0, top: 0 }]);
      }
      await img.jpeg({ quality: 82 }).toFile(path.join(T, "qa", name));
      console.log(`qa/${name}: ${review.length} to review, ${rest.length} other in the area (${W}x${pageH})`);
    }
    // a sheet that got shorter must not leave an old last page behind
    for (let n = pages.length + 1; fs.existsSync(path.join(T, "qa", `${a.key}-${n}.jpg`)); n++) fs.rmSync(path.join(T, "qa", `${a.key}-${n}.jpg`));
  }
  md.push("Attribution: 3D base data: Google. Image models: xAI Grok Imagine, Google Gemini. Map overlay: © OpenStreetMap contributors, ODbL.", "");
  // a run that changes nothing leaves README.md as it was (only its date line would differ)
  const readme = path.join(T, "qa", "README.md");
  const old = fs.existsSync(readme) ? fs.readFileSync(readme, "utf8") : null;
  const strip = (s) => s.replace(/^Updated [^ ]+\. /m, "");
  if (old === null || strip(old) !== strip(md.join("\n"))) fs.writeFileSync(readme, md.join("\n"));
  fs.writeFileSync(sheetsPath, JSON.stringify(sheets, null, 1) + "\n");
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const cmd = process.argv[2];
  if (cmd === "mark") {
    mark({ cells: (process.env.QA_CELLS || "").split(/[\s,]+/).filter(Boolean), markValue: (process.env.QA_MARK || "").trim(),
      note: (process.env.QA_NOTE || "").trim().slice(0, 300), pick: (process.env.QA_PICK || "").trim() });
  } else if (cmd === "sheet") {
    await sheet();
  } else {
    console.error("usage: node qa.mjs sheet | mark (env QA_CELLS, QA_MARK, QA_NOTE, QA_PICK)");
    process.exit(2);
  }
}
