// Whole-map end-to-end sweep: opens the site in Chromium, visits a grid of views that
// covers the map rectangle (cells i -64..41, j -17..4; docs/grid.md), waits for each view's
// tiles, and records per view:
//   * paper share: fraction of screen pixels that are the paper colour (undrawn);
//   * tile requests that failed or were not answered 200 (and whether they came from the CDN);
//   * console errors and page errors.
// It writes <out>/report.json, one screenshot per view and <out>/overview.jpg, all the views
// laid out in their map positions, for a by-eye review of the whole map.
//
//   node tests/sweep.mjs [url] [out-dir] [--cols=N] [--rows=N] [--viewport=1440x900]
//
// Needs `playwright-core` (or `playwright`) and `sharp` resolvable, and a Chromium (CHROME_PATH).
// Default url: the live site. View coords are image-plane px from the pyramid origin (cell
// (-64.5, -17.5) corner), scale = world px per CSS px (crates/viewer/src/platform.rs).
import { mkdir, writeFile } from 'node:fs/promises';

const pw = await import('playwright-core').catch(() => import('playwright'));
const sharp = (await import('sharp')).default;
const args = process.argv.slice(2);
const flag = (k, d) => args.find((a) => a.startsWith(`--${k}=`))?.split('=')[1] ?? d;
const [url = 'https://jonathanperis.dev/itaverso/', out = 'sweep-out'] = args.filter((a) => !a.startsWith('--'));
const [vw, vh] = flag('viewport', '1440x900').split('x').map(Number);
const CELL = 896;
const RECT = { w: 106 * CELL, h: 22 * CELL }; // cells i -64..41, j -17..4
const SCALE = Number(flag('scale', '4.4')); // a mid zoom-out on desktop (the limit is about 8.9 at 1440 x 900, #135)
const cols = Number(flag('cols', String(Math.ceil(RECT.w / (vw * SCALE)))));
const rows = Number(flag('rows', String(Math.ceil(RECT.h / (vh * SCALE)))));
const PAPER = [232, 228, 220];
await mkdir(out, { recursive: true });

const browser = await pw.chromium.launch({
  executablePath: process.env.CHROME_PATH,
  args: (process.env.SWEEP_ARGS || '--use-angle=metal --enable-gpu --ignore-gpu-blocklist').split(' '),
});
const page = await browser.newPage({ viewport: { width: vw, height: vh } });
const views = [];
let cur = null;
page.on('console', (m) => { if (cur && m.type() === 'error') cur.console.push(m.text().slice(0, 200)); });
page.on('pageerror', (e) => { if (cur) cur.errors.push(String(e).slice(0, 200)); });
page.on('response', (r) => {
  const u = r.url();
  if (!cur || !/\.webp($|\?)/.test(u)) return;
  cur.tiles++;
  if (r.status() !== 200) cur.badTiles.push(`${r.status()} ${u.slice(-60)}`);
  if (!u.includes('tiles.jonathanperis.dev') && !u.includes('/assets/tiles/')) cur.otherHost.push(u.slice(0, 80));
});
page.on('requestfailed', (r) => { if (cur && /\.webp/.test(r.url()) && r.failure()?.errorText !== 'net::ERR_ABORTED') cur.badTiles.push(`failed ${r.url().slice(-60)}`); });

let booted = false;
let canJump = false;
for (let r = 0; r < rows; r++) {
  for (let c = 0; c < cols; c++) {
    const x = Math.round((c + 0.5) * (RECT.w / cols));
    const y = Math.round((r + 0.5) * (RECT.h / rows));
    cur = { r, c, view: `${x},${y},${SCALE}`, tiles: 0, badTiles: [], otherHost: [], console: [], errors: [] };
    if (!booted || !canJump) {
      await page.goto(`${url}?view=${cur.view}&lang=pt`);
      await page.waitForFunction(() => document.documentElement.dataset.phase === 'map', null, { timeout: 90_000 }).catch(() => cur.errors.push('map never loaded'));
      if (!booted) {
        canJump = await page.evaluate(() => typeof window.itaverso?.goTo === 'function');
        booted = true;
      }
      const hasComplete = canJump && await page.evaluate(() => Boolean(window.itaverso?.marks?.viewport_complete));
      if (hasComplete) {
        await page.waitForTimeout(250);
      } else {
        // tiles settle: no new tile response for 1.5 s (max 15 s)
        let last = -1, still = 0;
        for (let k = 0; k < 30 && still < 3; k++) { await page.waitForTimeout(500); if (cur.tiles === last) still++; else { still = 0; last = cur.tiles; } }
        await page.waitForTimeout(800); // fade-ins
      }
    } else {
      const prevSeq = await page.evaluate(() => window.itaverso.marks.view_complete_seq ?? 0);
      await page.evaluate(([gx, gy, gs]) => window.itaverso.goTo(gx, gy, gs, false), [x, y, SCALE]);
      await page.waitForFunction(
        (s) => (window.itaverso?.marks?.view_complete_seq ?? 0) > s,
        prevSeq,
        { timeout: 15_000 },
      ).catch(() => cur.errors.push('view_complete timeout'));
      await page.waitForTimeout(200); // 150 ms tile fade-in
    }
    const shot = `${out}/v${String(r).padStart(2, '0')}_${String(c).padStart(2, '0')}.jpg`;
    const buf = await page.screenshot({ type: 'jpeg', quality: 70 });
    await writeFile(shot, buf);
    // paper share, ignoring the chrome panels (corners)
    const { data, info } = await sharp(buf).resize(240, 150, { fit: 'fill' }).removeAlpha().raw().toBuffer({ resolveWithObject: true });
    let paper = 0, n = 0;
    for (let i = 0; i < data.length; i += 3) {
      const px = (i / 3) % info.width, py = Math.floor(i / 3 / info.width);
      if ((px < 40 && py < 20) || (px > 210 && py > 85) || (px < 25 && py > 130)) continue;
      n++;
      if (Math.abs(data[i] - PAPER[0]) < 7 && Math.abs(data[i + 1] - PAPER[1]) < 7 && Math.abs(data[i + 2] - PAPER[2]) < 7) paper++;
    }
    cur.paperShare = +(paper / n).toFixed(3);
    cur.shot = shot;
    views.push(cur);
    console.log(`r${r} c${c} view=${cur.view} tiles=${cur.tiles} paper=${cur.paperShare} bad=${cur.badTiles.length} err=${cur.errors.length + cur.console.length}`);
  }
}
await browser.close();

// overview: views in their map positions
const W = 320, H = Math.round((W * vh) / vw);
const comps = [];
for (const v of views) {
  const lab = Buffer.from(`<svg width="${W}" height="18"><rect width="${W}" height="18" fill="black" opacity="0.55"/><text x="4" y="13" font-size="12" fill="white" font-family="Helvetica">r${v.r} c${v.c} paper ${(v.paperShare * 100).toFixed(0)}%${v.badTiles.length ? ' BAD TILES' : ''}${v.errors.length + v.console.length ? ' ERR' : ''}</text></svg>`);
  comps.push({ input: await sharp(v.shot).resize(W, H).composite([{ input: lab, top: 0, left: 0 }]).toBuffer(), left: v.c * (W + 2), top: v.r * (H + 2) });
}
await sharp({ create: { width: cols * (W + 2), height: rows * (H + 2), channels: 3, background: '#222' } })
  .composite(comps).jpeg({ quality: 75 }).toFile(`${out}/overview.jpg`);
const summary = {
  url, viewport: `${vw}x${vh}`, scale: SCALE, cols, rows, views: views.length,
  withBadTiles: views.filter((v) => v.badTiles.length).length,
  withErrors: views.filter((v) => v.errors.length || v.console.length).length,
  withOtherHost: views.filter((v) => v.otherHost.length).length,
  paperOver25pct: views.filter((v) => v.paperShare > 0.25).map((v) => `r${v.r}c${v.c}`),
};
await writeFile(`${out}/report.json`, JSON.stringify({ summary, views }, null, 1));
console.log(JSON.stringify(summary));
