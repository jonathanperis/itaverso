# Sharpness pass before/after (#164)

- **Measured:** 2026-11-28, headless Chromium on an Apple M1 (ANGLE Metal, WebGL2).
- **Pyramid input:** the same for every run, `tiles` at 6cfbf22 (1,138 stitched cores over a base layer of 31 cores, 5,121 tiles).
- **Builds:**
  - `before` is `main` at 15b479f: WebP quality 70, a 2 x 2 box filter, the level rounded.
  - `after` is this branch with its defaults.
- **Profiles:** phone, 390 x 844 at 3x; desktop, 1440 x 900 at 2x.
- **Harnesses:**
  - [`crates/viewer/tests/sharpness.mjs`](../../crates/viewer/tests/sharpness.mjs) (new) for the views and metrics;
  - [`stream-bench.mjs`](../../crates/viewer/tests/stream-bench.mjs) (#135) for streaming;
  - [`sweep.mjs`](../../crates/viewer/tests/sweep.mjs) for the whole map.
- **Raw results:** in [`164-runs/`](164-runs/).

## What changed

| Where | Before | After | Why |
|---|---|---|---|
| Tiler: WebP quality | 70 | **85** | fewer lossy artifacts on roofs, streets and foam |
| Tiler: downsampling | each child halved alone with a 2 x 2 box | **Lanczos3** over a 1024 px mosaic of the four children (on the parent's base layer), so the filter reads across their shared edges | the box filter compounds into a blur over 8 levels |
| Tiler: sharpening | none | **unsharp mask 0.2** (3 x 3 binomial) on z 7 and up | a light lift after downsampling; no visible halos at 0.2 |
| Viewer: level choice | nearest level (texel up to 1.41 physical px, magnified) | **finer level** once the first view is complete: bias 0.45, texel at most 1.035 px; phones (3x and up) capped at 0.2, at most 1.23 px | a magnified texel is soft |
| Viewer: camera | centre anywhere | centre **snapped to the physical pixel grid** (render only) | at a 1 : 1 texel ratio, bilinear sampling of an off-grid texel is a 50 / 50 blur |

The settings that change the tiles are tile inputs (`build.rs` hashes `down-<filter>-v2` and the sharpen amount), so the first build after this PR rewrites the whole pyramid, and the deploy uploads it all to R2 once (348 MB, 5,121 keys).

## Sharpness: before and after (median of 3 runs)

Each view is screenshotted at full device resolution once its tiles settle. The metrics come from the central 70 % of the screen:
- **lap:** variance of the Laplacian of the luminance, x 1000 / 255². The standard focus measure.
- **acut:** edge acutance: the mean Sobel gradient of the 10 % strongest edges, in grey levels per px.

The two columns in between take one side of the change at a time:
- **tiler only:** the new pyramid on the old viewer.
- **viewer only:** the old pyramid on the new viewer.

| Profile | View | Before lap / acut (z) | Tiler only | Viewer only | **After** |
|---|---|---:|---:|---:|---:|
| phone | centro (home zoom) | 1.61 / 25.60 (z8) | 1.62 / 25.63 | 1.61 / 25.60 | **1.62 / 25.63** (z8) |
| phone | centro-off (off the pixel grid) | 1.59 / 25.58 (z8) | 1.62 / 25.63 | 1.61 / 25.60 | **1.62 / 25.63** (z8) |
| phone | centro-close | 0.33 / 16.41 (z8) | 0.33 / 16.45 | 0.33 / 16.41 | **0.33 / 16.45** (z8) |
| phone | beach | 0.09 / 5.48 (z8) | 0.10 / 5.89 | 0.09 / 5.48 | **0.10 / 5.89** (z8) |
| phone | river | 0.70 / 15.87 (z7) | 0.93 / 17.90 | 1.31 / 19.23 | **1.67 / 21.57** (z7) |
| phone | airport (SDIM) | 0.14 / 9.55 (z6) | 0.22 / 11.42 | 0.55 / 14.36 (z7) | **0.73 / 15.85** (z7) |
| phone | base layer only | 0.06 / 7.54 (z6) | 0.07 / 7.68 | 0.06 / 7.54 | **0.07 / 7.68** (z6) |
| phone | zoom-out limit | 0.39 / 13.65 (z4) | 0.65 / 16.85 | 0.39 / 13.64 | **0.65 / 16.84** (z4) |
| desktop | centro (home zoom) | 2.90 / 30.52 (z7) | 3.40 / 33.36 | 2.90 / 30.52 | **3.40 / 33.36** (z7) |
| desktop | centro-off (off the pixel grid) | 0.76 / 22.52 (z7) | 0.95 / 24.47 | 2.90 / 30.52 | **3.40 / 33.36** (z7) |
| desktop | centro-close | 3.60 / 36.03 (z8) | 3.69 / 36.17 | 3.60 / 36.03 | **3.69 / 36.17** (z8) |
| desktop | beach | 0.13 / 11.59 (z7) | 0.17 / 12.90 | 0.44 / 14.76 (z8) | **0.46 / 14.80** (z8) |
| desktop | river | 0.28 / 12.42 (z6) | 0.45 / 15.20 | 0.93 / 17.53 (z7) | **1.26 / 19.17** (z7) |
| desktop | airport (SDIM) | 0.85 / 20.92 (z6) | 1.31 / 23.77 | 0.85 / 20.92 | **1.31 / 23.77** (z6) |
| desktop | base layer only | 0.32 / 13.85 (z5) | 0.35 / 14.07 | 0.32 / 13.86 (z6) | **0.35 / 14.08** (z6) |
| desktop | zoom-out limit | 0.82 / 20.53 (z5) | 1.34 / 24.44 | 2.58 / 27.52 (z6) | **3.77 / 30.37** (z6) |
| | **geometric mean vs before** | 1 / 1 | x1.26 / x1.09 | x1.54 / x1.12 | **x1.85 / x1.19** |

The three runs of each view gave the same numbers (the render is deterministic once settled).

Where nothing changes, the view is z 8 magnified (`centro-close` on both profiles, the phone at home zoom) or the base layer, which exists only up to z 5 and is upscaled under z 6 views. There only the source resolution can help (below). The largest gains:
- **Off-grid views at 1 : 1** (desktop `centro-off`, phone `river`): x3.8 and x1.9 from the pixel snap. A map left anywhere after a pan used to look like this; only views centred on an even pyramid px were crisp.
- **Mid zooms** (`river`, `airport`, `limit`): the finer level, plus the Lanczos pyramid, compound.

### Crops at 100 % (360 x 360 physical px from the screen centre; left before, right after)

- Desktop, 1440 x 900 at 2x: ![](164-desktop.jpg)
- Phone, 390 x 844 at 3x: ![](164-phone.jpg)

The views, as `?view=x,y,scale` (pyramid px of the centre, world px per CSS px):

| View | Where | `?view=` |
|---|---|---|
| centro | Centro around the Matriz, the home zoom | `57792,15680,4` |
| centro-off | the same, half a z 7 texel off the pixel grid | `57793,15681,4` |
| centro-close | Centro, zoomed in (z 8 magnified) | `57600,15800,2` |
| beach | beach front, Praia dos Sonhos (sand, kiosk, surf) | `58868,17100,3` |
| river | river and Atlantic Forest edge | `56702,10457,6` |
| airport | SDIM airfield | `63251,9622,8.5` |
| base | base layer only, inland north-west | `27328,4928,12` |
| limit | zoom-out limit over Centro (`scale` clamps) | `57792,15680,200` |

## Each candidate on its own (1 run; the old viewer except for the level rows)

| Candidate | lap / acut, geometric mean vs before | Pyramid bytes | Notes |
|---|---:|---:|---|
| WebP q80 | x1.016 / x1.006 | 279.9 MB (+28 %) | |
| WebP q85 | x1.031 / x1.009 | 340.5 MB (+55 %) | |
| WebP q90 | x1.027 / x1.010 | 417.8 MB (+91 %) | |
| Lanczos3, q70 | x1.035 / x1.026 | 219.6 MB (+0.3 %) | up to x1.15 lap on z 6 views |
| Catmull-Rom, q70 | x0.917 / x0.993 | 215.3 MB (-1.7 %) | softer than the box at 2 : 1; dropped |
| Lanczos3 + unsharp 0.2, q70 | x1.224 / x1.083 | 225.4 MB (+2.9 %) | crisper, no visible halos in the crops |
| Level bias 0.25 / 0.5 (`?lodbias=`) | same on these views | | +0 to +50 % tiles per view |
| Pixel snap (viewer build with the bias) | desktop `centro-off` 0.76 → 2.90 | | |

**WebP quality.** The screen metrics barely move with quality: the Laplacian also counts compression noise, and q70 mostly loses fine texture that is smaller than a screen pixel at the zooms people use. To find the knee, the encoder's own fidelity was measured instead: mean PSNR of 290 sampled tiles (200 at z 8, 60 at z 7, 30 at z 5) against the same tiles at q100.

| Quality | PSNR vs q100 | Worst tile | Pyramid | Mean per tile |
|---|---:|---:|---:|---:|
| 70 (before) | 34.1 dB | 30.8 dB | 219.0 MB | 42.8 KB |
| 80 | 36.0 dB | 33.1 dB | 279.9 MB | 54.7 KB |
| **85** | **38.2 dB** | **34.8 dB** | 340.5 MB | 66.5 KB |
| 90 | 42.2 dB | 36.4 dB | 417.8 MB | 81.6 KB |

The q100 reference shares q90's encoder decisions, so this table flatters q90. **85 is the pick:**
- It cuts the worst-tile error by a third (+4 dB).
- It stays inside the phone's first-view budget below.
- q90 would nearly double the bytes the phone loads, for a gain the screen metrics can't see.

The final pyramid (q85, Lanczos3, sharpen 0.2) is **347.7 MB, 67.9 KB per tile** (before: 219.0 MB, 42.8 KB): +59 %. R2 storage and egress are free; the cost is load time, measured next.

## Streaming (#135 acceptance; median of 3 interleaved runs, phone CPU 4x slower, throttled network)

| | Phone before | Phone after | Desktop before | Desktop after |
|---|---:|---:|---:|---:|
| Blank-tile frames after the first full view | 0 / 2,200 | **0** / 2,198 | 0 / 1,729 | **0** / 1,727 |
| Blank-tile frames in total (before the first full view) | 6 | 5 | 11 | 13 |
| Time to the first full view | 1,433 ms | **1,434 ms** (+0.1 %) | 508 ms | **540 ms** (+6.3 %) |
| Frames over 50 ms | 0 | 0 | 0 | 0 |
| Frame time p50 / p95 during motion | 16.7 / 16.8 ms | 16.7 / 16.8 ms | 16.7 / 16.7 ms | 16.7 / 16.7 ms |
| Tile requests (cancelled) | 209 (49) | 199 (51) | 265 (13) | 340 (40) |
| Tile MB over the script | 7.1 | 11.0 | 11.8 | 22.4 |

Both acceptance items hold: 0 blank frames after the first view, and a first full view within +20 %.

A first version used the finer level from the very first frame and failed on desktop: 977 ms against 616 ms, +59 %. The home view there is at scale 3.98, a hair under a power of two, so a strict "texel ≤ 1 px" rule fetched z 8 (30 tiles instead of 9) for a 0.5 % gain. Two changes fixed it:
- **Startup:** the level is rounded until the first full view, then biased. The view sharpens a moment later with the usual cross-fade from tiles that are already loaded, so it is never blank.
- **Slack:** the bias leaves 2^0.05 (3.5 %) of slack.

The phone moves less data per view than desktop, and its cap (0.2) keeps its request count where it was. Desktop pays +28 % requests and about twice the bytes over the scripted pans and zooms.

## Whole-map sweep

`tests/sweep.mjs` was run on the full build of this branch (both backends, the new pyramid, served locally; 1440 x 900, scale 4.4). Over 75 views it found 0 failed tile requests, 0 console or page errors, and no view over 25 % paper. The smoke test (`tests/smoke.mjs`) passes, and both builds stay within the size budget (gzip: WebGPU 3.04 MB, WebGL2 3.68 MB).

## Sampling

- **Sampler:** tiles are `Rgba8UnormSrgb` textures with Bevy's default sampler: linear, clamp to edge, no mipmaps. With the finer level a texel covers 0.5 to 1.035 physical px (1.23 px on phones), which bilinear sampling handles without mipmaps. Anisotropy does not apply to a flat, screen-aligned 2D map.
- **Fallbacks:** the 150 ms cross-fade and the upscaled parent fallback are only drawn while a tile is missing or fading. A settled view draws only the chosen level (plus the base z 5 tile where the pyramid stops), so they add no blur.
- **Overlap:** the 0.02 % tile overlap shifts texels by at most 0.05 px at tile edges.
- **Pixel grid:** the one real softening of settled views was the sub-pixel camera centre, now snapped (`CamState::render_center`). The snap moves the rendered view by under half a physical px and leaves the view state, the URL and the place highlight alone.

## Seam feather and tone match

These are unchanged by this PR:
- the seam stitcher's 14 px feather only blends the 128 px overlap between frames, at the cell edges;
- the base blend is a 48 m ramp at the detail's outer edge.

Neither touches cell interiors, so neither blurs them. The crops above are all from cell interiors.

## Source resolution: 2k output from xAI (documented, not called)

From the xAI docs (read 2026-11-28; no API call was made):

- [Image generation guide](https://docs.x.ai/developers/model-capabilities/images/generation): `grok-imagine-image-2.0` takes `resolution`: "Currently supported image resolutions are: `1k` (default when omitted), `2k`".
- The [REST reference](https://docs.x.ai/developers/rest-api-reference/inference/images) lists `resolution: "1k" | "2k" | "1.5k"` on both `POST /v1/images/generations` and **`POST /v1/images/edits`**, the endpoint the pipeline uses. Pixel sizes per value are not documented; whether 2k is 2048 px per side has to be checked on a real response.
- **Quality:** a separate `quality` parameter (`low`, `medium`, `auto`; edits default to `medium`) exists only for `grok-imagine-image-2.0`.
- **Price:** the [pricing page](https://docs.x.ai/developers/pricing) lists "grok-imagine-image-2.0 | $0.04 / image", with no 1k / 2k split. It also says "Images are billed at the quality they are served at", and edits are "billed for both the input image and the generated output image". So the real cost of a 2k edit is not documented. The response's `usage.cost_in_usd_ticks` would show it on the first call.
- **Rate limit:** 6 requests per second.

**What 2k would mean here:**
- **Resolution:** 2048 px per 256 m frame is 0.125 m/px, a new z 9 level with 4x the z 8 tiles (about 14,700 tiles, roughly 1 GB more at q85). It would only show when zoomed in past today's z 8 (the `centro-close` and phone home-zoom rows, the views this PR could not improve).
- **Cost:** at $0.04 per image, or more if 2k bills higher, the 969 drawn cells would cost about $39 or more to redraw, against the shared weekly quota and its 95 % stop rule.
- **Recommendation:** a 2-cell spike to see the real `cost_in_usd_ticks`, the output size and whether the style holds at 2k. Left to the owner; nothing here calls xAI.
