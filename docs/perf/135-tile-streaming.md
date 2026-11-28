# Tile streaming before/after (#135)

- **Measured:** 2026-11-28 with `crates/viewer/tests/stream-bench.mjs`, headless Chromium on an Apple M1 (ANGLE Metal, WebGL2).
- **Builds:** `main` at 591e895 with only blank-frame counting added (`before`), and this branch (`after`). Both use the same pyramid, from `tiles` at b61cbc7 (822 cells).
- **Profiles:**
  - Phone: 390 × 844 at 3x, CPU slowed 4x, 150 ms latency, 12 Mbit/s.
  - Desktop: 1440 × 900 at 2x, 40 ms latency, 40 Mbit/s.
- **Script:** the same scripted pans, flings and zooms with real touch, mouse and wheel input. Raw results are in `135-runs/`.

## Results (median of 3 runs)

| | Phone before | Phone after | Desktop before | Desktop after |
|---|---:|---:|---:|---:|
| Blank-tile frames after the first full view | 61 / 2,219 | **0** / 2,214 | 49 / 1,733 | **0** / 1,733 |
| Blank-tile frames in total | 101 | 12 | 67 | 11 |
| Time to the first full view | 4,621 ms | **1,413 ms** | 1,283 ms | **504 ms** |
| Frames over 50 ms | 15 | **0** | 0 | 0 |
| Frame time p50 / p95 during motion | 16.7 / 16.8 ms | 16.7 / 16.8 ms | 16.7 / 16.7 ms | 16.7 / 16.7 ms |
| fps p50 / p5 | 59.9 / 59.5 | 59.9 / 59.5 | 59.9 / 59.9 | 59.9 / 59.9 |
| Tile requests (cancelled) | 92 (0) | 163 (57) | 137 (0) | 245 (18) |
| Tile MB | 3.9 | 4.1 | 6.3 | 10.9 |

The extra requests on desktop come from the one-tile ring and the look-ahead prefetch. Cancelled requests are tiles that left the wanted list before they arrived.

## Frames

- **Phone, fling while zoomed in** (300 ms apart; top row before, bottom row after): ![](135-phone-fling.jpg)
- **Phone, first 4 s** (800 ms apart; top row before, bottom row after): ![](135-phone-startup.jpg)
- **Desktop, fling while zoomed in** (top before, bottom after): ![](135-desktop-fling.jpg)
- **Most zoomed-out view the script reaches:**
  - phone: [before](135-phone-zoomed-out-base.jpg), [after](135-phone-zoomed-out-after.jpg);
  - desktop: [before](135-desktop-zoomed-out-base.jpg), [after](135-desktop-zoomed-out-after.jpg).
- **Recordings (phone):** [before](135-phone-base.mp4), [after](135-phone-after.mp4).

## Known gap

The zoom and pan limits follow the bounding box of the drawn cells. Coverage is irregular (the river spine runs north of the coastal strip), so near the box edges a portrait phone can still show paper inside it. #137 fills the whole rectangle with a base layer, and then these bounds become the rectangle.
