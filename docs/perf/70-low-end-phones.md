# Low-end phone budget & post-simulation regression (#70, #62, #68)

- **Measured:** 2026-12-08 against live `https://jonathanperis.dev/itaverso/` (initial pass at deployed build `872dc1e`, PR #252 + PR #253; WebKit & 4G protocol re-run at `a1cad2d`, PR #255).
- **Hosts / browsers:**
  - Headless Chromium (`channel: 'chromium'`, Apple M1, `ANGLE (Apple, ANGLE Metal Renderer: Apple M1, Unspecified Version)`, WebGL2).
  - Playwright WebKit `27.2` (`webkit-2388` on macOS arm64; WebGPU `apple` + WebGL2 `Apple GPU`, Safari engine without CDP throttling).
  - `device_list` reported zero iOS Simulators and no Android SDK installed on this host, so physical Android/iPhone runs remain pending owner devices in Section 5.
- **Simulation & occlusion:** Full `#63`–`#67` simulation (cars, buses, beach life, lighting, weather, tide) and `#68` hybrid depth occlusion active (`occlusion: true`).
- **Bundle sizes (`Viewer` run `48104856644` / unchanged in `48162097862`):**
  - `webgl2`: `13,513,976 B` raw, `3,943,320 B` (`3.76 MiB`) gzip -9 (`49 %` of `8,000,000 B` budget), `2,670,857 B` (`2.55 MiB`) brotli -q11.
  - `webgpu`: `11,943,173 B` raw, `3,302,015 B` (`3.15 MiB`) gzip -9 (`41 %` of budget), `2,203,975 B` (`2.10 MiB`) brotli -q11.
- **Live telemetry status:** After redeploying `itaverso-server` on `live.jonathanperis.dev` (`Server image` run `48118113685`), `POST https://live.jonathanperis.dev/report` returned HTTP `204` across all subsequent WebKit and Chromium runs (`0` failed HTTP responses, `0` page errors). (Earlier runs at `872dc1e` logged expected `404` on `/report` before the VPS container restart.)

## 1. `#135` streaming regression check (build `872dc1e`, simulation + `#68` occlusion on)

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

## 2. WebKit 27.2 protocol runs (`iPhone 13` profile, build `a1cad2d`)

Measured on Playwright WebKit `27.2` (`390×844 @ 3x`, `isMobile: true`, unthrottled macOS host).

- **M7 Backend auto-pick:** `auto` selected `webgpu` (`navigator.gpu adapter ok`, adapter `apple`); forcing `?backend=webgl2` (`Apple GPU`) also rendered cleanly with occlusion active (`0` frames > 50 ms).

| Run | Protocol check | Backend | fps p50 / p5 | Frames > 50 ms (worst) | Blank after full (total) | Wasm heap | Notes |
|---|---|---|---:|---:|---:|---:|---|
| M1 median (3 runs: 1, 2, 0 jank) | `?bench=30` | WebGPU (`auto`) | **58.8 / 52.6** | **1** (69 ms) | **0** / 1,786 (13) | 55.13 MiB | p50 = 58.8 / p5 = 52.6 on all 3 runs |
| M7 fallback check | `?backend=webgl2&bench=30` | WebGL2 | **58.8 / 52.6** | **0** (24 ms) | **0** / 1,821 (17) | — | meets M1 budget on WebGL2 |
| M2 sprite load 1k | `?bench=30&n=1000` | WebGPU (`auto`) | **58.8 / 52.6** | **0** (24 ms) | **0** / 1,820 (19) | — | depth tiles cached: 48 |
| M2 sprite load 5k | `?bench=30&n=5000` | WebGPU (`auto`) | **58.8 / 52.6** | **0** (24 ms) | **0** / 1,825 (18) | — | depth tiles cached: 48 |
| M6 5-min soak | `?bench=300` | WebGPU (`auto`) | **58.8 / 52.6** | 1 (60 ms) | **0** / 17,545 (10) | 57.69 → 57.69 MiB (**0.00 %**) | `last60: 58.8 / 52.6` (100 % of M1), `context_lost: 0` |

## 3. Chromium `ANGLE Metal` WebGL2 — M5 4G cold load, M2 load, and M3/M6 soak

### 3a. M5 Cold load under exact 4G profile (`9 Mbit/s` down, `1.5 Mbit/s` up, `150 ms` RTT, median of 3 fresh contexts, build `a1cad2d`)

| Profile | CPU slowdown | First frame (median) | First tile (median) | Viewport complete total / post-WASM | Depth cache tiles | Wasm heap |
|---|---:|---:|---:|---:|---:|---:|
| Mid-range Android (`390×844 @ 3x`, `tier=standard`) | 4× CPU | 5,721 ms | 6,245 ms | 6,651 ms / **1,517 ms** | 28 | 42.50 MiB |
| Low-end Android (`360×800 @ 2x`, `tier=low`) | 6× CPU | 6,359 ms | 7,091 ms | 7,264 ms / **1,753 ms** | **32** (capped) | 29.31 MiB |

*Note on M5 total vs post-WASM:* CDP throttling applies to the cold `3.76 MiB` WebGL2 WASM+JS transfer (~5.1 s on 9 Mbit/s + 150 ms RTT); once WASM starts, tiles complete the first viewport in **1.52 s** (mid-range) and **1.75 s** (low-end), within the `<= 2 s` target.

### 3b. M2 sprite load & M3/M6 5-minute soak (PR #255 depth budget verified live on `a1cad2d`)

| Run | Viewport / tier | Throttling | fps p50 / p5 (all) | Frames > 50 ms (worst) | Blank after full (total) | Depth cache tiles | Colour cache / req / evict | Ctx losses |
|---|---|---|---:|---:|---:|---:|---|---:|
| M2 Mid `n=1000` (`bench=30`) | `390×844 @3x` (`standard`) | 4× CPU | **59.9 / 52.1** | 1 (145.9 ms) | **0** / 1,779 (3) | 48 | 64 cap | **0** |
| M2 Mid `n=5000` (`bench=30`) | `390×844 @3x` (`standard`) | 4× CPU | **59.9 / 52.6** | **0** (32.9 ms) | **0** / 1,783 (4) | 48 | 64 cap | **0** |
| M2 Low `n=1000` (`bench=30`) | `360×800 @2x` (`tier=low`) | 6× CPU | **59.9 / 49.8** | 3 (363.5 ms) | **0** / 1,746 (4) | **32** | 48 cap | **0** |
| M2 Low `n=5000` (`bench=30`) | `360×800 @2x` (`tier=low`) | 6× CPU | **59.9 / 46.1** | 3 (343.4 ms) | **0** / 1,712 (4) | **32** | 48 cap | **0** |
| M6 Low 5-min soak (`bench=300`) | `360×800 @2x` (`tier=low`) | 6× CPU, 4G `9/1.5` | **59.9 / 48.8** (`last60: 59.9 / 49.8`) | **2** (84.1 ms) | **0** / 17,500 (3) | **32** (`8 MiB`) | 48 (2,738 / 2,690) | **0** |

*M3 Low-end 5-min soak heap check (`bench=300`):* `29.31 MiB` at minute 1 → `31.44 MiB` at minute 5 (**+7.25 %**, within `<= 10 %`). PR #255 (`effective_depth_cache = 32` + `params.uploads = 2` depth uploads/frame) cut the worst frame spike during the 5-min low-end soak from `400.8 ms` (`872dc1e`) to **`84.1 ms`** (`a1cad2d`).

## 4. Prior baseline scripted `?bench=` runs (build `872dc1e`, pre-PR #255 depth cap)

| Metric | Low-end Android soak (`tier=low`, 5 min) | Mid-range Android (`tier=standard`, 30 s) | Desktop (`tier=standard`, 30 s) |
|---|---:|---:|---:|
| Viewport / DPR / CPU / Net | 360×800 @2x / 6× / 150 ms 12 Mbit | 390×844 @3x / 4× / 150 ms 12 Mbit | 1440×900 @2x / 1× / unthrottled |
| fps p50 / p5 (all / last 60 s) | 60.2 / 50.3 (59.9 / 50.3) | 59.9 / 53.2 (same) | 59.9 / 55.2 (same) |
| Frames over 50 ms (worst) | 2 (400.8 ms) | **0** (33.8 ms) | **0** (20.2 ms) |
| Blank-tile frames after full (total) | **0** / 17,920 (3) | **0** / 1,755 (6) | **0** / 1,846 (6) |
| Context losses / page errors | **0** / **0** | **0** / **0** | **0** / **0** |

## 5. Physical devices (pending owner runs)

Run the protocol from [`docs/research/viewer-poc-protocol.md`](../research/viewer-poc-protocol.md) on the live site:

- **Quick 30 s pass:** `https://jonathanperis.dev/itaverso/?debug=1&bench=30`
- **5-minute low-end soak:** `https://jonathanperis.dev/itaverso/?debug=1&bench=300`

| Target class | Device / OS / browser | Backend | fps p50 / p5 | Frames > 50 ms | Viewport complete | Wasm heap / cache | Blank frames | Ctx losses |
|---|---|---|---:|---:|---:|---:|---:|---:|
| Low-end Android (Galaxy A15 / A05s / Moto G24 class) | _pending_ | WebGL2 | — | — | — | — | — | — |
| Mid-range Android (A55 / Moto G85 class) | _pending_ | WebGPU / WebGL2 | — | — | — | — | — | — |
| iPhone (12–15, iOS Safari) | _pending_ | WebGPU / WebGL2 | — | — | — | — | — | — |
