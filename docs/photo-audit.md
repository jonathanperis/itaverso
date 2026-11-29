# Photo audit: every cell against real imagery (#149)

- **Built by:** [`pipeline/photo-audit.mjs`](../pipeline/photo-audit.mjs), with the metrics in [`photometrics.mjs`](../pipeline/photometrics.mjs), satellite in [`satellite.mjs`](../pipeline/satellite.mjs) and the shared Google budget in [`budget.mjs`](../pipeline/budget.mjs).
- **Runs in:** the `Audit tiles against photos` workflow ([`photo-audit.yml`](../.github/workflows/photo-audit.yml)). It is paid (Google only), dispatched by hand, and makes **no xAI calls**.
- **Rule:** [ADR-001, amendment of 2026-11-29](adr/001-base-imagery.md#amendment-2026-11-29-google-imagery-in-audit-jobs-149).
  - Google imagery is used only inside the job and only numbers are stored.
  - The report shows our drawing and OSM, never Google pixels.
- **Outputs**, on the `tiles` branch:
  - `tiles/qa/photo-audit.json`: per-cell metrics, score, reasons, run id, and the Google requests of every run;
  - `tiles/qa/photo-audit.md`: worst first, with crops in `tiles/qa/photo-audit/<cell>.jpg`;
  - `tiles/runs/<run>.json`: the run record;
  - after a calibration run, `tiles/qa/photo-audit-calibration.json`.
- **Atlas:** the `photo_*` columns of `atlas.gpkg` (#148) are filled by the next `Stitch tiles and QA` run.

## What is compared

For each cell, the stored stitched core (`tiles/stitched/<area>/<cell>.webp`) is compared with three sources:

1. **The Google 3D render of the cell.** It uses the same grid camera, frustum and SSE as generation (`render.mjs`), so the two images share a pixel grid.
   - The render's core (the middle 896 px of the 1024 px frame) is compared at 1 m/px (224 px) and in 8 m blocks.
   - The render is deleted as soon as the cell is scored.
2. **Google 2D satellite**, if `satellite` is on.
   - The Map Tiles API tiles (z 18, 0.54 m/px) are fetched over the core's ground footprint and held in memory only.
   - Each analysis pixel is placed by the exact inverse of the grid projection at h = 0, followed by Web Mercator.
   - In our 45° view, tall objects lean up the screen and the satellite is nadir, so only ground layout is compared. Blocks with many edges (buildings) are down-weighted by `1 / (1 + (edges / 40)²)`.
3. **OpenStreetMap roads** (`pipeline/roads.json`, from `tools/grid/query4.overpassql`, ODbL), drawn with a width per road class. OSM water is already checked by `audit.mjs` (#138).
   - Google Open Buildings v3 (CC BY 4.0) is **not used yet**. The only public download is whole S2 cells of the Brazil coast (several hundred MB to GB compressed) for a 30 km strip. A later step can extract the Itanhaém subset once and cache it.

## Metrics

All of these are in `photo-audit.json`, per cell, under `metrics`.

| Metric | Meaning |
|---|---|
| `structure` | Pearson correlation of Sobel edge magnitudes, render vs drawing, at the best shift in ±32 px (`shift_px`). `structure_unaligned` is the same at shift 0. |
| `orientation` | Magnitude-weighted mean of cos(2 × edge-direction difference) at that shift: 1 means the same edges, 0 unrelated. |
| `land_water`, `water_invented`, `water_missing` | Share of 8 m blocks, decisive on both sides (≥ 60 % water or ≤ 20 %), where render and drawing agree on water vs land. The render's no-mesh background (open sea) counts as water. |
| `class_agreement`, `classes` | 1 − total variation of the water, vegetation, sand and built-up shares per block, averaged. Per class: the share on each side and the soft IoU over blocks. |
| `invented` | Share of blocks drawn as built-up structure (≥ 35 % built and edge-rich) where the photo is natural (water, vegetation or sand ≥ 70 %, built ≤ 10 %) or flat. |
| `missing` | The reverse: built-up, edge-rich blocks in the photo drawn as natural and plain. |
| `dark` | Share of pixels in solid black blotches of the drawing where the photo is not dark. |
| `roads` | Share of OSM road pixels that look like a road (not water, vegetation or dark) in the drawing and in the render. The reason fires only when the drawing is below the threshold **and** 0.2 below the render, so roads hidden under trees in the photo don't count. |
| `satellite` | `land_water` and `vegetation` agreement with the satellite (edge-down-weighted), plus the satellite's water and vegetation shares and `coverage`. |

- **Score:** the weighted sum of the deficits (weights in the config). A higher score is worse.
- **Suspect:** any metric past its threshold. `reasons` lists which ones.
- Cells whose render is more than 80 % open-sea background skip the structure tests and carry no structure deficit in the score.
- The satellite metrics count only when the warped tiles cover at least `satellite.min_coverage` (50 %) of the core.

Colour classes are simple and live in the config:

- **Photo:** water by hue (150° to 250°), saturation and smoothness; vegetation by green hue; sand when warm and bright; dark; built-up for the rest.
- **Drawing:** the style's rules from `water.mjs`.

## Caps and cost

| Item | Price (2026-11-28, [pricing](https://developers.google.com/maps/billing-and-pricing/pricing)) | Per run (default / hard max) | Whole map, 969 cells |
|---|---|---|---|
| Photorealistic 3D Tiles: root request (1 per browser session of ≤ 30 cells) | Owner's billing report: billed per root; tile requests $0 (#2, #17). Estimated at $0.006 per root. | 1 per 30 cells | ~33 sessions ≈ $0.20 |
| 3D tile requests | $0 on the billing report (runaway guard only) | 15,000 / 60,000 | ~500–900 per cell |
| Map Tiles API: 2D Map Tiles (satellite) | 100,000 free a month, then $0.60 per 1,000 (100k–1M). Session token requests are not billed. Quota: 15,000 a day, 6,000 a minute per project. | 1,500 / 5,000 | 12–16 tiles per cell, fewer with reuse inside a run: about 6,000–15,000 in total, inside the free tier; at most ~$9 at list price |

Budget and limits:

- **Cumulative budget.** `budget.mjs` estimates every run record as roots × $0.006 + 2D tiles × $0.0006, with no free tier, so it is a worst case.
  - Generate tiles and the photo audit share the cap (`GOOGLE_TASK_BUDGET_USD`, at most $325).
  - Each run's 2D cap is lowered further to what is left of that budget.
- **Refusals.** After 10 failed 2D requests the satellite pass stops for the run. If 3 or more 3D tiles fail in one frame, the run stops.
- **Time.** Rendering takes about 1 min per cell. The job allows 150 min, and no new render starts after 120 min.
  - The default run is 30 cells, so the whole map takes about 33 runs.
  - Up to ~100 cells fit in one run (`max_cells: 100`, `max_google_requests: 60000`, several sessions in a loop), so about 10 runs.

## Calibration (do this on the first dispatch)

The thresholds in [`pipeline/photo-audit.config.json`](../pipeline/photo-audit.config.json) start from synthetic tests. They need one real calibration run, because Google can only be rendered in CI.

1. **Dispatch** `Audit tiles against photos` with `calibrate: true` and `satellite: true`, keeping the other defaults.
   - It audits the known-good cells: `x2_y-14`, `x-6_y-6`, `x0_y-9`, and Centro `x0_y0` to `x2_y2`.
   - It also renders the cells of the known-bad candidates and scores those candidates against the same render:
     - the earlier `tile-v6` attempts kept in `tiles/river-forest/history/`;
     - `x18_y-5`, a copy of the style reference;
     - `x2_y-17`, surf drawn inland.
   - Cost: 14 renders in one session ($0.006) and about 200 satellite tiles.
2. **Read** `tiles/qa/photo-audit-calibration.json`. For each threshold it gives:
   - the good and bad values;
   - whether they separate;
   - a suggestion: the midpoint when they separate, else the 5th (or 95th) percentile of the good values.
3. **Set the thresholds.** Copy the suggestions that make sense into `photo-audit.config.json`, bump its `version`, and open a PR.
   - Overlapping metrics keep a value just inside the good range.
   - Scores and reasons are a pure function of the stored metrics. Every run re-scores every stored cell with the current config, so new thresholds reach the whole map without re-rendering. A dispatch with nothing left to audit only re-scores and makes no Google call.
   - If the photo colour classes misread the render (for example, river water read as vegetation), adjust `photo_classes` first. The per-class shares in `photo-audit.json` show it.
4. **Audit the map.** Dispatch `areas: all` runs until every cell is scored. Each run picks the cells not audited yet, or whose core changed since.
5. **Triage.** Go through `photo-audit.md`, worst first. Review every suspect cell by eye, then either accept it or re-roll it within the re-roll caps and the xAI quota rule. Then post a summary on #149 with the spend (Google $, 0 xAI).

## Mock mode (free, in CI)

`PHOTO_AUDIT_MOCK=1 node photo-audit.mjs` runs the whole path with no Google call:

- the "render" is the stored stylized core and its neighbours, made photo-like and shifted by (8, −4) px;
- the "satellite" is sampled from the cores through the real Web Mercator and grid projections.

`test-photo-audit.mjs` runs it end to end on three synthetic cells. It also covers:

- alignment;
- an invented forest and missing blocks;
- a water swap and a dark blotch;
- the satellite reprojection (error under 1 level);
- the 2D cap and the refusal stop;
- the budget sum and the calibration suggestions.

`test.mjs` runs all of these in Pipeline CI and in the workflows' self-test.

## Queueing

The workflow uses a `queue` job instead of a concurrency group. It waits for earlier unfinished runs of `generate-tiles.yml`, `stitch-tiles.yml` and `photo-audit.yml`, the same FIFO mechanism #163 adds to those two workflows.

- **Conflicts.** The audit only writes its own files (`qa/photo-audit*`, `runs/<run>.json`), so it can't conflict with another writer's push.
- **After #163 merges,** add `photo-audit.yml` to the queue list of the other two workflows, so they also wait for a running audit.
