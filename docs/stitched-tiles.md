# Stitched tiles: the canonical output of the tile pipeline

- **Issue:** #35 (epic #32). **Consumed by:** pyramid builder #36, QA contact sheets #38.
- **Built by:** [`pipeline/stitch.mjs`](../pipeline/stitch.mjs) (`node stitch.mjs`), run after every `generate-tiles` run and by the free `stitch-tiles` workflow.
- **Lives on:** the `tiles` branch, under `tiles/stitched/`. Stylized pixels only (ADR-001).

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
  "version": "stitch-v1",           // stitcher version; a new version rewrites every core
  "core_px": 896, "metres_per_px": 0.25, "feather_px": 14,
  "sea_model": "procedural-sea-v2",
  "placement": "...",                // the rule in the table above
  "cells": {
    "x-1_y0": {
      "i": -1, "j": 0, "area": "centro", "file": "centro/x-1_y0.webp",
      "status": "done",              // from coverage.json: done | flagged
      "source": "centro/x-1_y0.webp", "source_sha256": "...",  // stored stylized frame it came from
      "model": "grok-imagine-image-2.0", "prompt_version": "tile-v1", "procedural_sea": false,
      "tone": { "known_blocks": 96, "mean_abs_change": 2.4 },   // low-frequency tone match
      "seams": { "left": { "cost": 31.2, "overlap_share": 1, "cut_every_16px": [64, 61, null, ...] } }
    }
  }
}
```

- `cut_every_16px`: depth (px, 0 to 127) of the seam into the frame from that side, sampled every 16 px along the edge; `null` where the path did not cross existing content.
- `seams` only lists the sides that overlapped tiles placed earlier.
- A rebuild is deterministic for a given set of stored tiles and stitcher version. When a cell is re-rolled, its core and the cores of later cells in tile order can change, so #36 should rebuild pyramid tiles whose cores changed (compare files or `source_sha256`).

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

Cores are cut from the canvas after every cell is placed.

## Limits

- The whole set is restitched on every run: about 2 minutes for the 94 Phase 2 cells on a laptop. Memory grows with the drawn area, at about 4 MB per cell. For the full city (969 cells), stitch by region or keep only unfinished cores in memory. That is not needed at Phase 2 scale.
- The river recolour follows OSM. Where the model drew the river more than about 28 px away from OSM, or where a stream has no OSM line, that water keeps the sea colour until the cell is redrawn with the river prompt (`tile-v5`).
