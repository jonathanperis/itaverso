# Viewer POC benchmark protocol

Issue #7, part of epic #6. This protocol defines how the Rust + Bevy viewer (#8, #9, #10)
and the TypeScript + PixiJS baseline (#11) are measured on real phones (#12), so that #13 can be
decided with numbers instead of impressions. Both POCs must run the same scene: the same tile
pyramid, the same sprite counts and paths, the same URL parameters, and the same overlay fields.

## 1. What is being tested

| Workload | Default | Knob |
|---|---|---|
| Deep-zoom pyramid, 512 px tiles, 5 levels (z0 to z4, 8192 px at z4), PNG | always on | `?lodbias=`, `?cache=` (LRU size, tiles) |
| Moving sprites in one draw call, CPU-simulated every frame | 1,000 | `?n=1000 / 5000 / 10000` |
| Depth occlusion (per-tile depth pyramid rendered to an off-screen target) | on | `?occlusion=0` |
| Backend | auto (`navigator.gpu` adapter, otherwise WebGL2) | `?backend=webgpu / webgl2` |
| Canvas resolution | device pixel ratio | `?dpr=1 / 2 / 3` |
| Scripted camera: Lissajous pan and zoom across levels z1 to z4 | off | `?bench=<seconds>` |

The bar at the bottom of the POC page switches all of these, so nothing needs typing on the phone.

## 2. Target devices

Brazil's phone market is mostly Samsung A-series, Motorola G-series and Xiaomi/Redmi, plus
iPhones. These are the minimum targets. Equivalent devices are fine; record the exact model.

| Tier | Reference device (or equivalent) | SoC / GPU | Browser | Why |
|---|---|---|---|---|
| iPhone | iPhone 13 (or 12 to 15), iOS 26 | A15, Apple GPU | Safari 26 (WebGPU on by default) | Safari is the riskiest engine, and the only iOS engine. |
| Mid-range Android | Samsung Galaxy A55 / A54, or Moto G85, Android 14+ | Exynos 1480 (Xclipse 530) / Snapdragon 6 Gen 3 (Adreno 710) | Chrome stable | The typical "good" phone of the target audience. |
| Low-end Android | Samsung Galaxy A15 / A05s, or Moto G24, Android 13+ | Helio G99 / G85 (Mali-G57 / G52) | Chrome stable | The floor: it must work, but can be slower. |
| Reference (sanity) | any laptop | any | Chrome stable | Separates "the POC is slow" from "the phone is slow". |

Optional: a second iPhone a few years older (iPhone 11, A13) and an Android tablet.

For each device, record the model, OS version, browser version, display refresh rate, and the GPU
adapter string the overlay shows.

## 3. Conditions

- Phone battery above 50 %, unplugged, Low Power Mode / Battery Saver **off** (iOS Low Power Mode caps
  rendering at 30 fps), brightness about 50 %, room temperature, phone cool to the touch at the start.
- Close all other apps and tabs. Use a fresh tab and portrait orientation.
- Wait 5 s after the page settles before starting a measured run.
- On 120 Hz phones, note the refresh rate. Safari caps `requestAnimationFrame` at 60 fps unless the
  ProMotion feature flag is on. Leave it at default and compare against 60.

### Network profile

- **TTFT and cold-load runs:** "4G" = **9 Mbit/s down, 1.5 Mbit/s up, 150 ms RTT**, with a cold cache
  (clear site data first). This is roughly Chrome DevTools' "Fast 4G" preset.
  - Android: `chrome://inspect` remote DevTools, Network tab, custom throttling profile.
  - iPhone: Settings, Developer, Network Link Conditioner, custom profile with the same numbers.
  - Also do one run on the phone's real cellular connection and note the carrier and signal.
- **fps and soak runs:** normal Wi-Fi, warm cache. The network should not limit frame rate.

## 4. Metrics, how to read them, and pass thresholds

All numbers come from the POC's on-screen overlay. **copy stats** (or **copy result** after a bench) puts
a JSON report and a ready-made table row on the clipboard.

| # | Metric | How | Pass (iPhone and mid-range Android) | Low-end Android |
|---|---|---|---|---|
| M1 | **fps while panning, p50 / p5** (p5 = 95th-percentile frame time) | `?bench=30`, 3 runs at `n=1000`, take the median run. Cross-check the overlay's "panning" line while panning by hand. | p50 ≥ 55 and p5 ≥ 45 (60 Hz) | p50 ≥ 30 and p5 ≥ 24 |
| M2 | fps at higher load | `?bench=30&n=5000`, 1 run. `n=10000` is informational. | p50 ≥ 50 | informational |
| M3 | **Memory** | Overlay "mem wasm" (wasm linear memory, all browsers) and "js" (Chrome only), read at the end of the bench and soak runs. On iOS, also note any tab reload ("A problem repeatedly occurred"). | wasm ≤ 256 MB; growth from minute 1 to minute 10 ≤ 10 % | wasm ≤ 256 MB, no reloads |
| M4 | **Compressed bundle size** | `sizes.json`, shown in the overlay as "bundle": wasm + JS glue, `brotli -q 11` and `gzip -9`. GitHub Pages serves gzip. A CDN would serve brotli. Tiles are excluded because they stream. | ≤ 8 MB gzip (hard limit from #6). Target ≤ 4 MB brotli. | same |
| M5 | **Time to first tile** (TTFT) | Overlay "first tile" = ms from navigation start until the first tile of the current view has loaded. Also record "first frame" and "viewport" (all visible tiles loaded). 4G profile, cold cache, 3 runs, median. | TTFT ≤ 3 s; first frame ≤ 2.5 s | TTFT ≤ 5 s |
| M6 | **After 10 minutes** | `?bench=600` (the "soak 10 min" button). Compare the result's `last60` p50 / p5 with the M1 run, and note battery % used and how warm the phone gets. | No crash, reload or context loss (overlay "context lost" / "errors" stay empty). `last60` p50 ≥ 90 % of the M1 p50. Battery use ≤ 5 % (informational). | no crash |
| M7 | **WebGPU vs WebGL2** | Repeat M1 with `?backend=webgpu` and `?backend=webgl2` wherever WebGPU exists. Record which backend `auto` picked (`backend_reason` in the JSON). | Auto-pick works with no reload loop, and the **WebGL2 build meets M1 on its own** (it is the fallback for every device without WebGPU). | WebGL2 must load and render |
| M8 | Correctness (qualitative) | Pan and pinch by hand for 1 min at every zoom level. | No visible seams or holes between tiles (the magenta corner ticks must meet as clean "+" marks), and sprites hidden behind buildings, never drawn over them. Planes are always on top. | same |

A tier **passes** when M1, M3, M4, M5, M6 and M7 all pass. M2 and M8 are recorded but do not block on
their own, although an M8 failure is a bug to fix before #13.

### Refinements to the proposed criteria in #6

- "≥ 50 fps while panning" becomes **p50 ≥ 55 and p5 ≥ 45** (iPhone and mid-range). A 50 fps average can hide
  regular stutter. The p5 bound caps the slowest 5 % of frames at about 22 ms.
- "≤ 8 MB compressed" stays as the hard limit, measured as **gzip** because that is what GitHub Pages sends.
  Brotli is recorded too, with a target of 4 MB.
- "TTFT ≤ 3 s on 4G" now has a fixed network profile and a cold cache, and adds "first frame" so the engine's
  start-up cost can be separated from tile download time.
- "No crash after 10 min" adds a sustained-performance bound (≥ 90 % of the M1 p50 in the last minute) to
  catch thermal throttling and leaks.
- "Works on WebGL2" now means the **WebGL2 build alone** meets M1 on the iPhone and mid-range tiers. Rendering
  is not enough.
- The low-end tier gets its own, lower bar: it must work well enough, but cannot veto the stack by itself.

## 5. Run order per device

1. **Cold load (M4, M5):** clear site data, set the 4G profile, and open the URL 3 times (clear between runs).
   Note first frame, first tile and viewport from the overlay.
2. **Bench (M1, M3, M7):** Wi-Fi, no throttling. Run **bench 30 s** 3 times with `auto`, then 3 times with
   each forced backend that differs from `auto`. After each run, press **copy result** and paste it into
   the results doc.
3. **Load (M2):** run **bench 30 s** with `n=5000` once, and with `n=10000` once.
4. **Soak (M6):** note the battery %, run **soak 10 min**, then copy the result and note the battery % again
   and whether the phone feels warm or hot.
5. **Manual (M8):** use **interactive** mode. Pan, pinch and fling for 1 min at every zoom level, including
   while tiles are loading.
6. Optional: screen-record one bench run per device for #12.

## 6. Results template (for `docs/research/viewer-poc.md`, #12)

The **copy result** button produces the middle columns of this row. Fill in the device columns by hand.

| Device | OS / browser | Stack | Backend | n | p50 | p5 | p50 last 60 s | p5 last 60 s | frames > 50 ms | worst ms | TTFT ms | wasm heap | bundle (br / gz) | ctx lost | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|

## 7. Notes and known limitations of the method

- p50 / p5 come from the engine's own frame delta (`Time<Real>` in Bevy). This is the time between
  `requestAnimationFrame` callbacks, so it includes browser compositing delays but not display latency.
- GPU memory cannot be measured from a web page. The tile cache is bounded (`?cache=`, default 64 tiles, about
  128 MB of RGBA textures for colour + depth), so watch for reloads and context loss instead.
- The bench path is deterministic, so runs are comparable across devices and between the Bevy and PixiJS
  POCs. #11 should implement the same `?bench=` script and overlay fields.
