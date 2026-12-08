# Low-end phone budget & post-simulation regression (#70, #62, #68)

- **Measured:** 2026-12-08 against live `https://jonathanperis.dev/itaverso/` (deployed build `872dc1e`, PR #252 + PR #253).
- **Host / browser:** Headless Chromium (`channel: 'chromium'`, Apple M1, `ANGLE (Apple, ANGLE Metal Renderer: Apple M1, Unspecified Version)`, WebGL2). Playwright WebKit is not installed locally, so physical iPhone and physical Android devices remain pending owner runs below.
- **Simulation & occlusion:** Full `#63`–`#67` simulation (cars, buses, beach life, lighting, weather, tide) and `#68` hybrid depth occlusion active (`occlusion: true`).
- **Bundle sizes (`Viewer` run `48104856644`):**
  - `webgl2`: `13,513,976 B` raw, `3,943,320 B` (`3.76 MiB`) gzip -9 (`49 %` of `8,000,000 B` budget), `2,670,857 B` (`2.55 MiB`) brotli -q11.
  - `webgpu`: `11,943,173 B` raw, `3,302,015 B` (`3.15 MiB`) gzip -9 (`41 %` of budget), `2,203,975 B` (`2.10 MiB`) brotli -q11.
- **Note on live telemetry:** `POST https://live.jonathanperis.dev/report` returned HTTP `404` during these checks (2–6 responses per session) because the VPS live server container is still awaiting its rebuild/restart; zero unexpected HTTP or page errors occurred.

## 1. `#135` streaming regression check (simulation + `#68` occlusion on)

Measured with the same 11-segment touch/mouse/wheel drag-fling-zoom protocol as [`crates/viewer/tests/stream-bench.mjs`](../../crates/viewer/tests/stream-bench.mjs), run against live `https://jonathanperis.dev/itaverso/?backend=webgl2&debug=1` under CDP CPU & network emulation (CDP throttles both initial WASM download and R2 `.webp` tiles, whereas the earlier local `stream-bench.mjs` run in [`135-tile-streaming.md`](135-tile-streaming.md) throttled tiles only):

| Metric | Phone (`390×844 @3x`, `4×` CPU, `150 ms / 12 Mbit/s`) | Desktop (`1440×900 @2x`, `1×` CPU, `40 ms / 40 Mbit/s`) |
|---|---:|---:|
| Blank-tile frames after first full view | **0** / 2,188 | **0** / 1,740 |
| Blank-tile frames in total | 6 | 14 |
| Frames over 50 ms | **0** | **0** |
| Frame time p50 / p95 / p99 / max | 16.7 / 16.7 / 16.8 / 33.4 ms | 16.7 / 16.7 / 16.8 / 33.4 ms |
| fps p50 / p5 | **59.9 / 59.9** | **59.9 / 59.9** |
| Viewport complete (from navigation / post-WASM) | 6,207 ms / **1,350 ms** | 2,487 ms / **435 ms** |
| Tile cache cap / requested / evicted | 64 / 160 / 96 | 64 / 317 / 253 |
| Streamed colour tiles (`tiles.jonathanperis.dev/t/`) | 161 (12.66 MiB) | 317 (23.85 MiB) |
| Streamed depth tiles (`tiles.jonathanperis.dev/d/`) | 63 (0.77 MiB) | 154 (0.89 MiB) |
| Depth / colour byte overhead | **6.10 %** (≤ 25 %) | **3.72 %** (≤ 25 %) |

Separately, a fresh-view Centro check across zooms `z8` (`scale=1.5`: 9.67 %), `z7` (`3.0`: 7.76 %), `z6` (`6.0`: 8.90 %), and `z5` (`12.0`: 8.34 %) streamed `1,217,384 B` of depth tiles vs `14,228,174 B` of colour tiles (**8.56 %** total). Across the whole built pyramid (`2,127,426 B` depth vs `813,452,730 B` colour), depth adds `0.26 %`.

## 2. `#70` scripted `?bench=` runs & 5-minute low-end Android soak (emulated Chromium)

Measured via the viewer's built-in Lissajous tour (`?bench=300` for the 5-minute soak and `?bench=30` for quick profiles) on live `https://jonathanperis.dev/itaverso/?backend=webgl2&debug=1`:

| Metric | Low-end Android soak (`tier=low`, 5 min) | Mid-range Android (`tier=standard`, 30 s) | Desktop (`tier=standard`, 30 s) |
|---|---:|---:|---:|
| Viewport / DPR | 360×800 @ 2x (`tier=low`) | 390×844 @ 3x | 1440×900 @ 2x |
| Throttling (CPU / network) | 6× CPU, `150 ms / 12 Mbit/s` | 4× CPU, `150 ms / 12 Mbit/s` | 1× CPU, unthrottled |
| Depth target size | 180×400 | 195×422 | 720×450 |
| fps p50 / p5 (all frames) | **60.2 / 50.3** (17,938 frames) | **59.9 / 53.2** (1,801 frames) | **59.9 / 55.2** (1,801 frames) |
| fps p50 / p5 (last 60 s) | **59.9 / 50.3** (3,594 frames) | 59.9 / 53.2 (1,801 frames) | 59.9 / 55.2 (1,801 frames) |
| Frames over 50 ms (worst) | 2 (400.8 ms) | **0** (33.8 ms) | **0** (20.2 ms) |
| Blank-tile frames after first full view (total) | **0** / 17,920 (3) | **0** / 1,755 (6) | **0** / 1,846 (6) |
| Viewport complete (from nav / post-WASM) | 6,886 ms / 1,770 ms | 6,368 ms / 1,548 ms | 1,095 ms / 317 ms |
| Wasm heap / JS heap | 32.75 MiB / 35.07 MiB | 42.75 MiB / 25.76 MiB | 41.75 MiB / 30.56 MiB |
| GPU tile cache cap (req / evicted) | 48 (2,756 / 2,708) | 64 (270 / 206) | 64 (542 / 478) |
| Depth / colour streamed ratio | 3.06 % (6.00 / 195.90 MiB) | 5.01 % (0.90 / 18.01 MiB) | 3.45 % (1.25 / 36.37 MiB) |
| Context losses / page errors | **0** / **0** | **0** / **0** | **0** / **0** |

## 3. Physical devices (pending owner runs)

Run the protocol from [`docs/research/viewer-poc-protocol.md`](../research/viewer-poc-protocol.md) on the live site:

- **Quick 30 s pass:** `https://jonathanperis.dev/itaverso/?debug=1&bench=30`
- **5-minute low-end soak:** `https://jonathanperis.dev/itaverso/?debug=1&bench=300`

| Target class | Device / OS / browser | Backend | fps p50 / p5 | Frames > 50 ms | Viewport complete | Wasm heap / cache | Blank frames | Ctx losses |
|---|---|---|---:|---:|---:|---:|---:|---:|
| Low-end Android (Galaxy A15 / A05s / Moto G24 class) | _pending_ | WebGL2 | — | — | — | — | — | — |
| Mid-range Android (A55 / Moto G85 class) | _pending_ | WebGPU / WebGL2 | — | — | — | — | — | — |
| iPhone (12–15, iOS Safari) | _pending_ | WebGPU / WebGL2 | — | — | — | — | — | — |
