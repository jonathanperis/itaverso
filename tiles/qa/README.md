# Manual QA (#38)

Updated 2026-11-29T05:35:38.351Z. Stylized tiles, stitched cores and OpenStreetMap only (ADR-003 section 5); raw renders are never shown.

Each sheet lists the cells that need review first (rejected, flagged, or re-rolled and not reviewed yet): the stitched cell with 40 m of its neighbours (dashed square = the cell), the same with an OSM overlay (cyan coastline, blue river, orange main road, pink dashed residential areas), and the kept candidates. All other cells follow as small thumbnails.

**Mark a cell:** run the `Stitch tiles and QA (free)` workflow with `cells`, `mark` (accept or reject), an optional `note`, and optionally `pick` (a candidate file name below) to make that candidate the tile.
**Re-roll a cell:** run `Generate tiles [paid]` with `cells`, a `prompt_version` and `attempts_per_cell`. At most 3 manual re-rolls per cell per phase; every candidate is kept until one is picked.

## Centro (`centro`)

Contact sheet: `qa/centro.jpg` in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/centro.jpg` (docs/source-bucket.md).


## Praia dos Sonhos + Cama de Anchieta + Boca da Barra (`sonhos-boca`)

Contact sheet: `qa/sonhos-boca.jpg` in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/sonhos-boca.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-5_y-1 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x-5_y-1__tile-v3__46106361923-1.webp` |

## Cibratel, Jardim Suarão, Belas Artes (`inner-ring`)

Contact sheet: `qa/inner-ring.jpg` in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/inner-ring.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-33_y2 | flagged | reference_copy, geometry, framing, seam | tile-v6 | 1 of 3 | not reviewed | `x-33_y2__tile-v3-noref__46134994239-1__a2.webp` |
| x-34_y2 | flagged | reference_copy, geometry, framing, seam | tile-v6 | 1 of 3 | not reviewed | `x-34_y2__tile-v3-noref__46134994239-1__a3.webp` |
| x-36_y2 | flagged | reference_copy, geometry, framing, seam | tile-v6 | 1 of 3 | not reviewed | `x-36_y2__tile-v3__46137241714-1__a3.webp` |
| x-37_y2 | flagged | geometry, framing, seam | tile-v6 | 2 of 3 | not reviewed | `x-37_y2__tile-v6__46171785104-1__a1.webp`<br>`x-37_y2__tile-v6-noref__46171785104-1__a2.webp`<br>`x-37_y2__tile-v3__46137241714-1__a1.webp` |
| x2_y-4 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x2_y-4__tile-v3__46115327187-1.webp` |
| x-38_y2 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-38_y2__tile-v6__46171785104-1__a1.webp`<br>`x-38_y2__tile-v3__46137241714-1__a1.webp` |

## Gaivota, Loty, Jardim Coronel and the south strip (`south-strip`)

Contact sheet: `qa/south-strip.jpg` in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/south-strip.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-63_y0 | flagged | framing | tile-v7-inland | 0 of 3 | not reviewed | - |
| x-62_y2 | flagged | seam | tile-v7-inland | 0 of 3 | not reviewed | - |
| x-61_y4 | flagged | geometry, framing, seam | tile-v6-noref | 0 of 3 | not reviewed | - |
| x-62_y4 | flagged | framing, seam | tile-v6-noref | 0 of 3 | not reviewed | - |
| x-63_y4 | flagged | geometry, framing, seam | tile-v6-noref | 0 of 3 | not reviewed | - |
| x-64_y4 | flagged | seam | tile-v6 | 0 of 3 | not reviewed | - |
| x-53_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-53_y3__tile-v3__46145920548-1__a1.webp` |
| x-59_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-59_y3__tile-v5__46150868468-1__a2.webp` |
| x-60_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-60_y3__tile-v5__46150868468-1__a1.webp` |

## River and Atlantic Forest edge (`river-forest`)

Contact sheet: `qa/river-forest.jpg` in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/river-forest.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-2_y-3 | flagged | reference_copy, framing, seam | tile-v7-inland | 1 of 3 | not reviewed | `x-2_y-3__tile-v5__46154849540-1__a1.webp` |
| x-1_y-4 | flagged | reference_copy, geometry, framing | tile-v7-inland | 3 of 3 | not reviewed | `x-1_y-4__tile-v7-inland__46185498114-1__a1.webp`<br>`x-1_y-4__tile-v7-inland-noref__46185498114-1__a2.webp`<br>`x-1_y-4__tile-v6__46172215571-1__a1.webp`<br>`x-1_y-4__tile-v6-noref__46172215571-1__a2.webp`<br>`x-1_y-4__tile-v3-noref__46154849540-1__a3.webp` |
| x2_y-17 | flagged | reference_copy, geometry, framing, seam | tile-v7-inland | 3 of 3 | not reviewed | `x2_y-17__tile-v7-inland__46183598435-1__a2.webp`<br>`x2_y-17__tile-v7-inland__46183598435-1__a1.webp`<br>`x2_y-17__tile-v6__46172215571-1__a1.webp`<br>`x2_y-17__tile-v6-noref__46172215571-1__a2.webp`<br>`x2_y-17__tile-v3__46159461168-1__a1.webp` |
| x10_y-5 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x10_y-5__tile-v3__46156909973-1__a1.webp` |
| x1_y-16 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x1_y-16__tile-v6__46172215571-1__a2.webp`<br>`x1_y-16__tile-v6__46172215571-1__a1.webp`<br>`x1_y-16__tile-v5__46156909973-1__a1.webp` |
| x18_y-5 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x18_y-5__tile-v7-inland__46183598435-1__a1.webp`<br>`x18_y-5__tile-v6__46171806724-1__a2.webp`<br>`x18_y-5__tile-v6__46171806724-1__a1.webp`<br>`x18_y-5__tile-v3__46159461168-1__a1.webp` |

Attribution: 3D base data: Google. Image model: xAI Grok Imagine. Map overlay: © OpenStreetMap contributors, ODbL.
