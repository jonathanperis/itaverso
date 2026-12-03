# Stitched tiles: the canonical output of the tile pipeline

- **Issue:** #35 (epic #32). **Consumed by:** pyramid builder #36, QA contact sheets #38.
- **Built by:** [`pipeline/stitch.mjs`](../pipeline/stitch.mjs) (`node stitch.mjs`), run after every `generate-tiles` run and by the free `stitch-tiles` workflow. Incremental: only what changed is restitched ([below](#incremental-stitching-125)).
- **Lives on:** the `tiles` branch, under `tiles/stitched/`. Stylized pixels only (ADR-001).
- **Tile atlas:** `tiles/atlas.gpkg` and `tiles/atlas.geojson` map every cell and pyramid tile to WGS84 ground footprints with their metadata, for audits ([below](#tile-atlas-which-real-place-each-cell-and-tile-shows-148)).

## What #36 should read

One seam-resolved **core image per cell**. Cores tile the canvas exactly, with no overlap and no gaps, so the pyramid builder places them side by side and never needs to know about frames, overlaps, seams or tone.

| Item | Value |
|---|---|
| File | `tiles/stitched/<area>/x<i>_y<j>.webp` (area keys as in `pipeline/cells.json`) |
| Size | 896 × 896 px, RGB, WebP quality 90 |
| Scale | 0.25 m per px across the screen (z 8 of the pyramid, `docs/grid.md`) |
| Placement | the core of cell (i, j) covers canvas px x ∈ [896 i − 448, 896 i + 448), y ∈ [896 j − 448, 896 j + 448); canvas (0, 0) is the seed point, y grows down the screen (toward the sea) |
| Missing cells | no file; the cell is not drawn yet (see `coverage.json`) |
| Index | `tiles/stitched/index.json` |

`index.json`:

```jsonc
{
  "version": "stitch-v2",           // stitcher version; a new version rewrites every core
  "osm_water": "osm-water-v6",      // water from OSM composite (step 6), null when OSM_WATER=0
  "core_px": 896, "metres_per_px": 0.25, "feather_px": 14,
  "sea_model": "procedural-sea-v2",
  "placement": "...",                // the rule in the table above
  "code": "...",                     // hash of the stitch code, data and encoder (#125); a new one restitches everything
  "previews": { "centro/preview.jpg": "..." }, // input hash of each preview (#125)
  "cells": {
    "x-1_y0": {
      "i": -1, "j": 0, "area": "centro", "file": "centro/x-1_y0.webp",
      "status": "done",              // from coverage.json: done | flagged
      "source": "centro/x-1_y0.webp", "source_sha256": "...",  // stored stylized frame it came from
      "model": "grok-imagine-image-2.0", "prompt_version": "tile-v1", "procedural_sea": false,
      "tone": { "known_blocks": 96, "mean_abs_change": 2.4 },   // low-frequency tone match
      "seams": { "left": { "cost": 31.2, "overlap_share": 1, "cut_every_16px": [64, 61, null, ...] } },
      "osm_water": { "model": "osm-water-v6", "osm_water_share": 0.33, "blended_share": 0.2, "replaced_share": 0.14 }, // coast and river cells only
      "inputs": { "place": "...", "out": "...", "water": "..." }, // step keys (#125): see Incremental stitching
      "core_raw_sha256": "..."       // SHA-256 of the core's raw RGB pixels, before WebP
    }
  }
}
```

- `cut_every_16px`: depth (px, 0 to 127) of the seam into the frame from that side, sampled every 16 px along the edge; `null` where the path did not cross existing content.
- `seams` only lists the sides that overlapped tiles placed earlier.
- A rebuild is deterministic for a given set of stored tiles and stitcher version. When a cell is re-rolled, its core and the cores of neighbouring cells can change, so #36 should rebuild pyramid tiles whose cores changed (compare files or `core_raw_sha256`). A core whose pixels did not change keeps its file, byte for byte.

Also written by the stitcher (for people, not for #36): `tiles/phase2-preview.jpg` and `tiles/<area>/preview.jpg` (cores at 1 m/px), and `tiles/stitched/phase2-seams.jpg` (the same with every seam path drawn in red: the QA view of seams).

## How a core is made

The stored tiles on the `tiles` branch are the 1024 px **frames** the model returned (already given the v0 tone match in the job). The stitcher places them on one sparse canvas, one at a time, in tile order (`order.mjs`, breadth-first from the seed):

1. **Tone match.** The new frame is compared with what is already on the canvas where they overlap, in 32 px blocks pooled over 96 px. Each block gets a per-channel gain (clamped to 0.85–1.18) and offset. The field is filled into the rest of the frame by smooth interpolation, smoothed, and faded out by a cosine over 768 px from the overlap. Only low frequencies change; detail is kept.
2. **Seam.** On every side that overlaps the canvas, a minimum-cost path runs along the 128 px overlap, chosen by dynamic programming. The cost of cutting at a given depth is the mean colour difference plus half the gradient-magnitude difference over the 29 px feather window. The path moves at most 1 px per step, and it stays 14 px clear of both ends of the overlap.
3. **Feather.** The new frame's weight ramps from 0 to 1 over 14 px on each side of the path. Where the canvas itself ends inside the frame (at the corner of a diagonal neighbour), its weight also fades over 28 px.
4. **Open sea last.** Procedural sea cells (`sea.mjs`, `procedural-sea-v3`: v2 with the swell following a smoothed coastline, because the real one jumps about 300 px at the river mouth) are placed after all model-drawn cells and are not tone-matched one by one:
   - **Tint.** One shared, smooth RGB offset field is fitted to the model-drawn water around all of them (64 px bins, filled and smoothed). The sea takes the colour of the neighbouring surf, and neighbouring sea cells stay identical in their overlaps, so there are no per-cell tone steps.
   - **Wide blend.** Each sea cell is drawn 192 px beyond its frame and blended with a 512 px ramp, so it reaches into the water of the model-drawn coast cells. Sand, rocks and land on the canvas are kept, using a water/surf colour mask.

5. **River colour** (owner decision 2026-11-28: river and estuary water is a darker, greener teal, not sea turquoise). Before tone matching, a cell in `pipeline/river.json` whose tile was drawn with a prompt that does not ask for it (no `"river_teal": true` in `prompts/<version>.json`) gets its river water recoloured (`river.mjs`, `river-teal-v1`). The mask comes from the OSM river and estuary polygons plus river and stream centrelines, never the sea, grown by 28 px and softened over 24 px. Inside it, pixels in the cyan-blue hue band turn 14° toward green, lose 22 % of their value and 10 % of their saturation. Line work, white foam, boats and banks are outside that band and keep their colour. The strength is the grown mask times a fade: the binary water mask blurred with a Gaussian (σ ≈ 35 px, three box passes), doubled and clamped to 1. It is full inside the water and at its edges, and falls smoothly to 0 about 100 px outside. So where the river polygons end at the coast, the teal fades into the sea instead of stopping, and the sea more than about 150 px from river water is never touched. The index records `river: { recolour, changed_share }`.

6. **Water from OSM, not from the model** (#138, `water.mjs`, `osm-water-v6`). The image model sometimes draws land in the sea: cliffs, islands, rows of houses, black smears (the west end of the south strip was the worst). After every model tile is placed, and before the open-sea cells, every cell whose core reaches OSM water gets procedural water composited over it. The OSM water (`osmwater.mjs`, © OpenStreetMap contributors, ODbL) is the sea seaward of `natural=coastline` (a pixel is sea when a ray down the screen crosses the coastline an even number of times, so islands stay land) plus the river and estuary polygons of `river.json`.
   - **Far zone:** more than 128 px (32 m) into the sea, or 20 px (5 m) into a river, from OSM land, the water is always procedural, feathered in over 96 px (24 px on rivers). OSM's coastline lies 30 to 70 m seaward of the waterline the model drew on this coast, so the margin keeps the model's beach and surf.
   - **Near zone (sea only):** between the coastline and the far zone, only "foreign" pixels are replaced: anything that is not water, surf or sand (roofs, vegetation, rock), dark blotches, and dark line work, grown by 8 px so whole objects go. Small objects (filling less than about a third of the 10 m around them) that stand mostly on beach-coloured sand within 10 m are kept: umbrellas, people, huts (#149). Larger ones are replaced.
   - **Beach line (#217, `beach.mjs`):** on the listed stretches the sea starts at one hand-set line (the coast line plus an offset per column), because each cell drew its own waterline. Seaward of it everything becomes procedural sea; landward, drawn sea within the stretch's fill depth becomes sand where most of the 12 m around is sea, so drains, streams, kiosks and umbrellas stay. Elsewhere, houses a cell drew on dry sand are not removed: redraw that cell. Sand zones (`ZONES`) also turn pockets of sea or ghost houses on the beach into sand, keeping the listed stream mouths. Change the line by editing `STRETCHES`.
   - **Rivers:** grey and white structures (bridges, boats, piers) are kept. River water is the river variant of `sea.mjs` (`procedural-river-v1`: the sea palette turned 14° toward green, value × 0.78, calm ripples, no foam), so it stays a darker green-teal than the sea; the sea fades into it over about 80 px at a river mouth.
   - **Colour:** two smooth tint fields (sea and river, 64 px bins), fitted to the model's own water in the cores of those cells, so the procedural water continues the colour next to it. The sea field is also the one the open-sea cells use.
   - **Seam-consistent and deterministic:** masks, distances and blurs are computed on a window padded by 256 px, the procedural water is a function of canvas coordinates, and the "foreign" classes are taken from the canvas before any composite is written, so the result does not depend on the order of cells and neighbouring cores agree on their shared edges. Open-sea cells are composited too (their cores hold the margins of the model frames around them) before they are blended. `OSM_WATER=0` turns the step off.
   - Unmapped rocks more than 32 m offshore are replaced too; mapped islands (closed coastline rings) are land and stay.

Cores are cut from the canvas after every cell is placed.

## Incremental stitching (#125)

A full stitch of the whole map takes about 24 minutes on a laptop and 35 on a runner (the 107 blended open-sea cells alone are 7 s each, single-threaded). Most runs change a handful of cells, so the stitcher keeps every step it computes in a **step cache** ([`pipeline/stitchcache.mjs`](../pipeline/stitchcache.mjs)) and recomputes only the steps whose inputs changed.

**Why not just "a cell and its 8 neighbours".** The stitch is order-dependent: each frame is tone-matched and seamed against what the cells placed before it left on the canvas, and it writes its whole 1024 px frame back, 64 px into each neighbour's core. So placing cell *d* depends on the *outputs* of the neighbours placed before it, which depend on theirs: a hash over the neighbours' frames alone would miss a change two cells away. The keys are a Merkle chain in tile order instead:

| Step | Key (SHA-256 of) | Stored |
|---|---|---|
| place a model frame (`inputs.place`) | code hash, cell, frame SHA-256, river recolour, and `[(id, out)]` of the 8-neighbours placed before it, in order | the 1024 px frame it wrote (`inputs.out` = its hash), tone and seam metadata |
| fit the tint fields | code hash, the extent, and the raw cores (after placement) of every wet model cell | the two offset fields |
| OSM water composite (`inputs.water`) | code hash, cell, which neighbours are wet, and the canvas (pixels and filled mask) over its core + 32 px before any composite | the composited core, the tint it was made with |
| open-sea cell (`inputs.sea`) | blended: code hash, cell, and the canvas over its frame + 192 px; far offshore: code hash, cell | the region it wrote, the tint it was made with |
| base frame | as a model frame, on the base canvas | as a model frame |

The **code hash** covers every module and data file the pixels depend on (`stitch.mjs`, `water.mjs`, `sea.mjs`, `river.json`, the OSM coastline, the grid parameters, …) and the sharp/libvips versions, so a code change restitches everything once. When a re-rolled cell's change does not reach a neighbour (its output comes out the same), the chain stops there.

**Exactness.** Every key covers all the inputs of its step, so a cached step is the step a full stitch would compute, and the canvas is the full stitch's byte for byte. One exception, on purpose: the tint fields are fitted to the water of *all* coast cells, so re-rolling one coast cell nudges them everywhere by tiny amounts and would redraw every composite and open-sea cell. A stored water or open-sea result is therefore reused when its key matches and the tint it was drawn with differs from this run's by at most `TINT_EPS` = 0.02 colour levels over the pixels it covers (`tintDelta`: the largest difference over the 64 px bins it samples, which bounds every pixel). Such a pixel can differ from a full stitch by at most 1 level, and only where the unrounded value is within 0.02 of a rounding boundary. `STITCH_TINT_EPS=0` makes the whole stitch exact; `FULL_STITCH=1` (the `full_stitch` workflow input) ignores the cache and the stored cores and refills the cache.

**Even green tone (#126).** Each cell is drawn on its own, so whole forest cells come out a little lighter or darker than their neighbours. As the last step, the mean green of each green cell (counting from 40% green, fully from 70%) is moved 70% of the way to the smoothed mean of the green cells within 3 of it (sigma 1.5 cells, at most 24 levels per channel, rounded to whole levels so that a redraw does not rewrite distant cells). The shift is one smooth field, weighted per pixel by how green it is, so it adds no seam and leaves water, roads and roofs alone; real light meadows lose a little contrast. It does not lower a step exactly at a cell edge (the seam does that); it lowers the slow step between whole cells. `even_tone` in `index.json` is the cell's own shift; a cell next to a shifted one is touched near that side without one. Code: `eventone.mjs`; `EVEN_TONE=0` turns it off.

**Outputs.** A core whose raw pixels (`core_raw_sha256`) and code hash are unchanged is not re-encoded, so its WebP stays byte-identical and the pyramid builder skips it. Previews are rewritten only when one of their cores (or, for the seam view, seam paths) changed. `index.json` keeps its `updated` time when nothing changed. The land/water audit reuses a cell's row and crop when its core and the audit code are unchanged (`qa/audit.json` `code`, rows carry `core_raw_sha256`), and the QA contact sheet of an area is redrawn only when its cells' tracker entries, cores, review neighbourhoods or kept candidates changed (`qa/sheets.json`).

**The cache.** A directory, `STITCH_CACHE` (default `stitch-cache/` next to `TILES_DIR`, `off` for none), of lossless WebP + JSON files, about 2 GB for the whole map. In Actions it is an `actions/cache` entry (`stitch-cache-v1-<run>`, restored from the newest one), saved only when the run stored something new. Entries the run did not use are pruned. Losing the cache only costs time: every miss is recomputed, and the result is the same. The step summary and the log show what was recomputed (`placement: 904 model cells, 3 stitched, 901 from the cache`, `water: …`, `open sea: …`, `cores: …, 9 written`).

**Tests.** `pipeline/test-incremental.mjs` (pipeline CI): a synthetic coast block stitched in full, again from the cache (nothing recomputed, identical), and after one frame changes (only that cell and the neighbours after it restitched; byte-identical to a fresh full stitch, metadata included); with a tint tolerance, within 1 level. The mock end-to-end run checks that a second stitch rewrites nothing.

**Measured on the archived `tiles` branch** (2026-11-28, 1,138 cells, a laptop; a runner is about 1.4 × slower), with the cache filled by a full stitch:

| Run | Restitched | Time |
|---|---|---:|
| full stitch (before #125) | everything | 1,427 s |
| full stitch (`FULL_STITCH=1`, fills the cache) | everything | 1,597 s |
| nothing changed (a QA mark) | 0 frames, 0 composites, 0 sea cells, 0 cores written | 58 s |
| one inland cell re-rolled (`x-22_y-5`) | 17 of 904 frames, 18 cores written | 64 s |
| one coast cell re-rolled (`x-53_y3`), default tolerance | 10 frames, 21 of 281 composites, 14 of 106 blended sea cells, 31 cores written | about 440 s |
| the same, `STITCH_TINT_EPS=0` (exact) | 10 frames, 73 composites, 28 sea cells | about 470 s |

Against a fresh full stitch of the same changed input, the exact run has 0 of 1,138 cores different (raw pixels) and identical index metadata; the default run differs in 5 cores, 336 pixels in all, by 1 level. The new full stitch's cores are byte-identical to the old stitcher's. The audit takes 107 s when every core changed and under 1 s when none did.

## Complete map: open sea and the base layer (#137)

The coverage's bounding rectangle (i −64..41, j −17..4, the pyramid's extent) has 2,332 cells and only 969 are planned. Two free or capped layers fill the rest:

- **Open sea everywhere.** `build_sea.py` also lists every *unplanned* cell of the rectangle whose core lies fully seaward of the coastline (area `open-sea` in `sea.json`, 169 cells). The stitcher draws them with no stored tile and writes their cores to `stitched/open-sea/` (status `done`, `procedural_sea: true`, `source: null`). Sea cells with no model-drawn neighbour are drawn straight into their core on a worker pool (`seapool.mjs`; identical to the blended path, since everything around them is the same procedural sea and tint). `OPEN_SEA=0` skips them (pipeline CI does).
- **Base layer** (`base.mjs`). The detail grid scaled by 8: one base cell covers 8 × 8 cells, its frame is 1024 px with an 896 px core, so one base px is 8 canvas px, 2 m of image plane, exactly one z 5 px. 14 × 3 = 42 base cells, `b<I>_<J>`, counted from the pyramid origin. Each is rendered with the grid camera centred on its core and a 2048 m frustum, stylized with `tile-base-v1`, and stored in `tiles/base/` (own `index.json`; `coverage.json` stays the detail tracker, but the spend goes into the same ledger and run records). Raw renders are transient, as for detail frames. `generate.mjs` with `AREA=base` (`Generate tiles [paid]`, area `base`) has hard caps for the whole layer over all runs: 50 xAI images and 60,000 Google tile requests, on top of the per-run caps. The stitcher places the base frames with the same seam stitcher on a base canvas and writes `stitched/base/b<I>_<J>.webp`; `index.json` gets a `base` entry:

```jsonc
"base": {
  "step_cells": 8, "metres_per_px": 2, "core_px": 896,
  "origin_canvas_px": [-57792, -15680], "span_canvas_px": 7168,
  "rect_cells": { "i": [-64, 41], "j": [-17, 4] },
  "cells": { "b8_2": { "I": 8, "J": 2, "file": "base/b8_2.webp", "status": "done", "source": "base/b8_2.webp", "source_sha256": "...", ... } }
}
```

- **Pyramid** (`crates/tiler`, `--base auto|on|off`, default `auto`). Every z 8 tile with detail starts from the base, upsampled bilinearly, and the detail cores go over it. Where a drawn cell meets an undrawn cell that the base covers, the detail fades into the base over 192 canvas px (48 m), inside the drawn cell. Levels z 5 and up are written over the whole rectangle; z 6 and z 7 only where detail exists, with the base under quadrants that have no child. `manifest.txt` starts with `# rect` and `# base` comment lines (the rectangle and every `done` base frame, in cells from the pyramid origin) so the viewer knows which cells the base covers.
- **Viewer** (`crates/viewer`). A cell with detail or base counts as drawn: no paper, no feather and no "em desenho" note there, and zoomed in past z 5 the viewer draws the base's z 5 tile upscaled. Paper shows only in cells of the rectangle with neither. At the rectangle's outer edge the map fades onto a dark map table with a faint grid, and pan and zoom limits follow the rectangle.

## Land/water audit

`node audit.mjs` (run by the free `Stitch tiles and QA` workflow after the stitch) scores every stitched core against the same OSM water and writes `tiles/qa/audit.md` (ranked table, crops, every cell), `tiles/qa/audit.json` and crops in `tiles/qa/audit/<cell>.jpg` (stylized core and the same with the OSM shoreline and the marks; raw renders are never shown). Metrics, as shares of the core: land offshore, water on land (solid blobs, not pools), black or near-black blotches, and rock or other non-sand ground on the sandy shore. A band along every OSM shoreline is ignored. A cell is suspect when any metric passes its threshold; real rocky shore (the centre, Praia dos Sonhos, the islands) and canals drawn wider than OSM's centreline show up as suspect and are accepted in review.

## Tile atlas: which real place each cell and tile shows (#148)

`itaverso-tiler atlas` (`crates/tiler/src/atlas.rs`), run by the free `Stitch tiles and QA` workflow after the stitch and the audit, writes **`tiles/atlas.gpkg`** (GeoPackage 1.4: SQLite that QGIS and GDAL open directly) and **`tiles/atlas.geojson`** (the same layers, for geojson.io) next to `coverage.json` on the `tiles` branch. It holds only geometry and metadata, no pixels (ADR-001), and it is never published to the site or to the public tile bucket. Each file is committed while it is at most 3 MB; above that the workflow warns and leaves it out, and the atlas should move to the private source bucket (#142). The same input gives byte-identical files, so a run that changes nothing commits nothing.

```sh
itaverso-tiler atlas --tiles <tiles dir> --out <dir> [--cells pipeline/cells.json] [--quality 85] [--filter lanczos3] [--sharpen 0.2] [--source auto] [--base auto]
```

All geometry is EPSG:4326 (lon, lat), computed with the grid maths of `itaverso-shared` (`px_to_lonlat`, docs/grid.md), never a second projection. The GeoPackage keeps full double precision; GeoJSON coordinates are rounded to 1e-6° (about 0.1 m).

| Table | Rows (2026-11-28) | What |
|---|---:|---|
| `cells` | 969 | One polygon per cell (planned cells from `pipeline/cells.json`, drawn ones from `coverage.json`, and open-sea cells the stitcher draws outside the plan): the ground footprint (h = 0) of its 896 px core, from the four core corners (224 m across the screen × 317 m of ground up it). Id, i, j, area, phase, issue; status (`done`, `flagged`, `todo` for planned cells not drawn yet) and the manual QA mark (`qa_mark` `accept`/`reject`, `qa_note`, `qa_at`, `qa_run`); model, prompt version and SHA-256, reference SHA-256, xAI request id; run id and URL, attempt, attempts, re-rolls; `cost_usd` (the kept image's run), `xai_usd_total` and `xai_calls_total` (every xAI call for the cell in `ledger.jsonl`, failed ones included; procedural sea rows are not calls); flag reasons, geometry score, sea share, seam MAD, Google tile requests, ZDR; the land/water audit (#138: `audit_score`, `audit_suspect`, `audit_reasons` and the four metrics, `osm_water_share`); the stitched core's hash (`core_hash`, the FNV-1a the pyramid builder uses), `source_sha256`, `procedural_sea`; the core's top-left canvas px, the centre's lon/lat, and `tiles_z8` (`x/y` of every z 8 tile it is drawn into). |
| `tiles` | 4,319 | One polygon per pyramid tile that has content (z 0–8): z, x, y, input `hash` (the same as `manifest.txt`; the tiler shares the code), `r2_key` (`t/z/x/y-<hash>.webp` on the tile CDN, #143), the detail cells it samples (`cells`) and the base-layer cores under it (`base_cells`, `b<I>_<J>`, #137; z 5 and up cover the whole rectangle, so many low-zoom tiles have base cells only). |
| `runs` | 44 | `tiles/runs/*.json`: run id and URL, start and end, area, prompt version, batch / done / flagged counts, stop reason, xAI calls, images and USD, Google tile and root requests, and estimated Google USD (`google_usd`: `est_usd`, or `best_usd` for early runs; `google_worst_usd` where recorded). |
| `areas` | 5 | Neighbourhoods: key, name, phase, issue. |
| `cell_tiles` | 6,022 | One row per cell and z 8 tile it is drawn into (GeoPackage only). At level z the tile is (x >> (8 − z), y >> (8 − z)). |

**Caveat: footprints are at ground level.** The camera looks down at 45°, so 1 m of height moves a point 2.83 px up the screen, the same as 1 m of ground toward the camera heading (330°, NNW). A tall object drawn in a cell can stand on the ground of the cell below it on screen, and the top of a 30 m building near a cell's upper edge is drawn in the cell above. To find what shows something h metres tall at a point, also check the cell that contains the point h metres toward bearing 330°.

### Opening it in QGIS over OpenStreetMap

1. Get the file from the private repo: `git fetch origin tiles && git show origin/tiles:tiles/atlas.gpkg > atlas.gpkg`.
2. In QGIS: Browser panel → XYZ Tiles → OpenStreetMap (built in; or add `https://tile.openstreetmap.org/{z}/{x}/{y}.png`). The basemap is © OpenStreetMap contributors (ODbL); keep the attribution on any screenshot.
3. Layer → Add Layer → Add Vector Layer → `atlas.gpkg`, and pick `cells` (and `tiles` if needed). QGIS reprojects to the map's EPSG:3857 on the fly.
4. Style `cells` by Categorized → `status`, or Graduated → `audit_score`; label with `id`. The identify tool shows every column, and `run_url` links to the run.
5. Queries: Database → DB Manager → GeoPackage → `atlas.gpkg` → SQL window, or `ogrinfo -ro atlas.gpkg -sql "…"`. The `ST_*` functions are GDAL's (QGIS and `ogrinfo` with the default dialect); the queries without them also run in plain `sqlite3`.

The GeoJSON is one FeatureCollection; each feature has a `layer` property (`cells` or `tiles`) and `runs` and `areas` are top-level members. Drag it into geojson.io, or filter it there by `layer`.

### Example queries

Flagged cells not yet reviewed in an area (a lon/lat box, here the west of the south strip; or use `area = 'south-strip'`):

```sql
SELECT id, area, flag_reasons, audit_reasons, run_url
FROM cells
WHERE status = 'flagged' AND qa_mark IS NULL
  AND ST_Intersects(geom, BuildMBR(-46.86, -24.23, -46.82, -24.19, 4326));
-- plain sqlite3: AND centre_lon BETWEEN -46.86 AND -46.82 AND centre_lat BETWEEN -24.23 AND -24.19
```

The cells behind a lat/lon (here the Igreja Matriz, the grid origin, which lands in `x0_y0`), with the run that drew them and the tiles that show them:

```sql
SELECT c.id, c.status, c.qa_mark, c.run_url, t.r2_key
FROM cells c
JOIN cell_tiles ct ON ct.cell_id = c.id
JOIN tiles t ON t.z = 8 AND t.x = ct.x AND t.y = ct.y
WHERE ST_Intersects(c.geom, ST_GeomFromText('POINT(-46.78859 -24.18321)', 4326));
```

Spend per neighbourhood (every xAI call in the ledger, so re-rolls count; Google tile requests of the kept renders):

```sql
SELECT a.name, count(*) AS cells, round(sum(c.xai_usd_total), 2) AS xai_usd,
       sum(c.xai_calls_total) AS xai_calls, sum(c.google_requests) AS google_requests
FROM cells c JOIN areas a USING (area)
GROUP BY a.area ORDER BY xai_usd DESC;
```

On 2026-11-28 (44 runs) this gives 41.60 USD for Cibratel / Jardim Suarão / Belas Artes, 26.24 for the river and forest edge, 14.31 for the south strip, 7.67 for Praia dos Sonhos / Boca da Barra and 5.65 for the Centro: 95.47 USD and 1,205 calls in all, the `xai_usd` and `xai_calls` totals of `coverage.json`. Per-run Google spend is in `runs.google_usd` (0.264 USD in all, `google_est_usd`).

## Limits

- An incremental stitch still builds the whole canvas in memory (from the cache), so memory grows with the drawn area, at about 4 MB per cell (about 5 GB for the whole rectangle). A full stitch (a stitch code change, `full_stitch`, or no cache) takes about 35 minutes on a runner.
- The river recolour follows OSM. Where the model drew the river more than about 28 px away from OSM, or where a stream has no OSM line, that water keeps the sea colour until the cell is redrawn with the river prompt (`tile-v5`).
