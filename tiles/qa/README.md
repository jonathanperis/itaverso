# Manual QA (#38)

Updated 2026-11-28T23:03:14.505Z. Stylized tiles, stitched cores and OpenStreetMap only (ADR-003 section 5); raw renders are never shown.

Each sheet lists the cells that need review first (rejected, flagged, or re-rolled and not reviewed yet): the stitched cell with 40 m of its neighbours (dashed square = the cell), the same with an OSM overlay (cyan coastline, blue river, orange main road, pink dashed residential areas), and the kept candidates. All other cells follow as small thumbnails.

**Mark a cell:** run the `Stitch tiles and QA (free)` workflow with `cells`, `mark` (accept or reject), an optional `note`, and optionally `pick` (a candidate file name below) to make that candidate the tile.
**Re-roll a cell:** run `Generate tiles [paid]` with `cells`, a `prompt_version` and `attempts_per_cell`. At most 3 manual re-rolls per cell per phase; every candidate is kept until one is picked.

## Centro (`centro`)

![contact sheet](centro.jpg)


## Praia dos Sonhos + Cama de Anchieta + Boca da Barra (`sonhos-boca`)

![contact sheet](sonhos-boca.jpg)


## Cibratel, Jardim Suarão, Belas Artes (`inner-ring`)

![contact sheet](inner-ring.jpg)

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-38_y2 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-38_y2__tile-v6__46171785104-1__a1.webp`<br>`x-38_y2__tile-v3__46137241714-1__a1.webp` |

## Gaivota, Loty, Jardim Coronel and the south strip (`south-strip`)

![contact sheet](south-strip.jpg)

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-53_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-53_y3__tile-v3__46145920548-1__a1.webp` |
| x-59_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-59_y3__tile-v5__46150868468-1__a2.webp` |
| x-60_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-60_y3__tile-v5__46150868468-1__a1.webp` |

## River and Atlantic Forest edge (`river-forest`)

![contact sheet](river-forest.jpg)

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x10_y-5 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x10_y-5__tile-v3__46156909973-1__a1.webp` |
| x1_y-16 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x1_y-16__tile-v6__46172215571-1__a2.webp`<br>`x1_y-16__tile-v6__46172215571-1__a1.webp`<br>`x1_y-16__tile-v5__46156909973-1__a1.webp` |
| x18_y-5 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x18_y-5__tile-v7-inland__46183598435-1__a1.webp`<br>`x18_y-5__tile-v6__46171806724-1__a2.webp`<br>`x18_y-5__tile-v6__46171806724-1__a1.webp`<br>`x18_y-5__tile-v3__46159461168-1__a1.webp` |

Attribution: 3D base data: Google. Image model: xAI Grok Imagine. Map overlay: © OpenStreetMap contributors, ODbL.
