# Manual QA (#38)

Updated 2026-12-03T04:39:00.087Z. Stylized tiles, stitched cores and OpenStreetMap only (ADR-003 section 5); raw renders are never shown.

Each sheet lists the cells that need review first (rejected, flagged, or re-rolled and not reviewed yet): the stitched cell with 40 m of its neighbours (dashed square = the cell), the same with an OSM overlay (cyan coastline, blue river, orange main road, pink dashed residential areas), and the kept candidates. All other cells follow as small thumbnails.

**Mark a cell:** run the `Stitch tiles and QA (free)` workflow with `cells`, `mark` (accept or reject), an optional `note`, and optionally `pick` (a candidate file name below) to make that candidate the tile.
**Re-roll a cell:** run `Generate tiles [paid]` with `cells`, a `prompt_version` and `attempts_per_cell`. At most 3 manual re-rolls per cell per phase, plus owner-approved extras in `pipeline/reroll-approvals.json`; every candidate is kept until one is picked.

## Centro (`centro`)

Contact sheet: `qa/centro.jpg` (a tall area continues in `qa/centro-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/centro.jpg` (docs/source-bucket.md).


## Praia dos Sonhos + Cama de Anchieta + Boca da Barra (`sonhos-boca`)

Contact sheet: `qa/sonhos-boca.jpg` (a tall area continues in `qa/sonhos-boca-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/sonhos-boca.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-6_y0 | done | - | tile-v7-inland-noref | 1 of 3 | not reviewed | `x-6_y0__tile-v3__46106361923-1.webp` |
| x-5_y-1 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x-5_y-1__tile-v3__46106361923-1.webp` |
| x-7_y0 | done | - | tile-v7-inland-noref | 1 of 3 | not reviewed | `x-7_y0__tile-v3__46106361923-1.webp` |
| x-8_y0 | done | - | tile-v7-inland-noref | 1 of 3 | not reviewed | `x-8_y0__tile-v3__46106361923-1.webp` |
| x-6_y2 | done | - | tile-v6-noref | 2 of 3 | not reviewed | `x-6_y2__tile-v6__46716189116-1__a2.webp`<br>`x-6_y2__tile-v6__46716189116-1__a1.webp`<br>`x-6_y2__tile-v3-noref__46108509062-1.webp` |

## Cibratel, Jardim Suarão, Belas Artes (`inner-ring`)

Contact sheet: `qa/inner-ring.jpg` (a tall area continues in `qa/inner-ring-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/inner-ring.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-1_y-3 | flagged | framing | tile-v8-inland-noref | 4 of 4 | not reviewed | `x-1_y-3__tile-v8-inland-noref__46992417745-1__a1.webp`<br>`x-1_y-3__tile-v8-inland-noref__46737553475-1__a2.webp`<br>`x-1_y-3__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-1_y-3__tile-v7-inland-noref__46706176635-1__a2.webp`<br>`x-1_y-3__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x-1_y-3__tile-v3__46115327187-1.webp`<br>`x-1_y-3__tile-v10-inland-noref__46792878370-1__a2.webp`<br>`x-1_y-3__tile-v10-inland-noref__46792878370-1__a1.webp` |
| x-32_y2 | flagged | geometry, framing, seam | tile-v6-noref | 1 of 3 | not reviewed | `x-32_y2__tile-v6-noref__47028783708-1__a2.webp`<br>`x-32_y2__tile-v3-noref__46133336018-1__a2.webp` |
| x-35_y2 | flagged | seam | tile-v6 | 1 of 3 | not reviewed | `x-35_y2__tile-v6__46818383530-1__a2.webp`<br>`x-35_y2__tile-v3__46134994239-1__a1.webp` |
| x40_y1 | flagged | seam | tile-v6-noref | 1 of 3 | not reviewed | `x40_y1__tile-v6-noref__47028783708-1__a1.webp`<br>`x40_y1__tile-v3-noref__46139071087-1__a2.webp` |
| x41_y1 | flagged | geometry, framing, seam | tile-v6-noref | 1 of 3 | not reviewed | `x41_y1__tile-v6-noref__47028783708-1__a1.webp`<br>`x41_y1__tile-v3-noref__46139071087-1__a2.webp` |
| x2_y-4 | done | - | tile-v7-inland | 1 of 3 | not reviewed | `x2_y-4__tile-v3__46115327187-1.webp` |
| x11_y-4 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x11_y-4__tile-v8-inland-noref__46737553475-1__a2.webp`<br>`x11_y-4__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x11_y-4__tile-v7-inland-noref__46706176635-1__a2.webp`<br>`x11_y-4__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x11_y-4__tile-v3-noref__46119218871-1__a3.webp`<br>`x11_y-4__tile-v10-inland-noref__46792981044-1__a1.webp` |
| x-14_y-6 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x-14_y-6__tile-v7-inland__46910935531-1__a1.webp`<br>`x-14_y-6__tile-v5__46123415051-1__a1.webp` |
| x22_y-2 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x22_y-2__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x22_y-2__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x22_y-2__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x22_y-2__tile-v6__46171806724-1__a1.webp`<br>`x22_y-2__tile-v6-noref__46171806724-1__a2.webp`<br>`x22_y-2__tile-v3__46126127783-1__a1.webp` |
| x-33_y2 | done | - | tile-v6-noref | 3 of 3 | not reviewed | `x-33_y2__tile-v6__46706203276-1__a1.webp`<br>`x-33_y2__tile-v6__46215349481-1__a1.webp`<br>`x-33_y2__tile-v6-noref__46706203276-1__a2.webp`<br>`x-33_y2__tile-v3-noref__46134994239-1__a2.webp` |
| x-34_y2 | done | - | tile-v6-noref | 3 of 3 | not reviewed | `x-34_y2__tile-v6__46818383530-1__a1.webp`<br>`x-34_y2__tile-v6__46706203276-1__a1.webp`<br>`x-34_y2__tile-v6__46215349481-1__a1.webp`<br>`x-34_y2__tile-v6-noref__46706203276-1__a2.webp`<br>`x-34_y2__tile-v3-noref__46134994239-1__a3.webp` |
| x-36_y2 | done | - | tile-v6-noref | 3 of 3 | not reviewed | `x-36_y2__tile-v6__46706203276-1__a2.webp`<br>`x-36_y2__tile-v6__46706203276-1__a1.webp`<br>`x-36_y2__tile-v6__46215349481-1__a1.webp`<br>`x-36_y2__tile-v6-noref__46991781948-1__a1.webp`<br>`x-36_y2__tile-v3__46137241714-1__a3.webp` |
| x-38_y-1 | done | - | tile-v7-inland-noref | 2 of 3 | not reviewed | `x-38_y-1__tile-v6__46172215571-1__a2.webp`<br>`x-38_y-1__tile-v6__46172215571-1__a1.webp`<br>`x-38_y-1__tile-v5__46137241714-1__a1.webp` |
| x-37_y2 | done | - | tile-v6-noref | 4 of 5 | not reviewed | `x-37_y2__tile-v6__46706203276-1__a2.webp`<br>`x-37_y2__tile-v6__46706203276-1__a1.webp`<br>`x-37_y2__tile-v6__46215349481-1__a1.webp`<br>`x-37_y2__tile-v6__46171785104-1__a1.webp`<br>`x-37_y2__tile-v6-noref__46171785104-1__a2.webp`<br>`x-37_y2__tile-v3__46137241714-1__a1.webp` |
| x-38_y2 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-38_y2__tile-v6__46171785104-1__a1.webp`<br>`x-38_y2__tile-v3__46137241714-1__a1.webp` |

## Gaivota, Loty, Jardim Coronel and the south strip (`south-strip`)

Contact sheet: `qa/south-strip.jpg` (a tall area continues in `qa/south-strip-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/south-strip.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-49_y3 | flagged | seam | tile-v6-noref | 1 of 3 | not reviewed | `x-49_y3__tile-v6-noref__47028759240-1__a1.webp`<br>`x-49_y3__tile-v3-noref__46145920548-1__a2.webp` |
| x-58_y4 | flagged | geometry, seam | tile-v6-noref | 2 of 3 | not reviewed | `x-58_y4__tile-v6__46818383530-1__a1.webp`<br>`x-58_y4__tile-v6__46706203276-1__a1.webp`<br>`x-58_y4__tile-v6-noref__46706203276-1__a2.webp`<br>`x-58_y4__tile-v3__46150868468-1__a1.webp` |
| x-63_y0 | flagged | framing | tile-v7-inland | 0 of 3 | not reviewed | - |
| x-59_y4 | flagged | geometry, seam | tile-v6-noref | 2 of 3 | not reviewed | `x-59_y4__tile-v6__46818383530-1__a1.webp`<br>`x-59_y4__tile-v6__46706203276-1__a1.webp`<br>`x-59_y4__tile-v6-noref__46706203276-1__a2.webp`<br>`x-59_y4__tile-v3-noref__46150868468-1__a2.webp` |
| x-62_y2 | flagged | seam | tile-v7-inland | 0 of 3 | not reviewed | - |
| x-60_y4 | flagged | geometry, framing, seam | tile-v6-noref | 2 of 3 | not reviewed | `x-60_y4__tile-v6__46818383530-1__a1.webp`<br>`x-60_y4__tile-v6__46706203276-1__a1.webp`<br>`x-60_y4__tile-v6-noref__46706203276-1__a2.webp`<br>`x-60_y4__tile-v3-noref__46150868468-1__a3.webp` |
| x-61_y4 | flagged | geometry, framing, seam | tile-v6-noref | 1 of 3 | not reviewed | `x-61_y4__tile-v6__46706203276-1__a1.webp`<br>`x-61_y4__tile-v6-noref__46215961043-1__a2.webp` |
| x-62_y4 | flagged | seam | tile-v6-noref | 1 of 3 | not reviewed | `x-62_y4__tile-v6__46706203276-1__a1.webp`<br>`x-62_y4__tile-v6-noref__46215961043-1__a2.webp` |
| x-64_y4 | flagged | geometry, seam | tile-v6-noref | 1 of 3 | not reviewed | `x-64_y4__tile-v6__46706203276-1__a1.webp`<br>`x-64_y4__tile-v6__46215961043-1__a2.webp` |
| x-53_y3 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-53_y3__tile-v3__46145920548-1__a1.webp` |
| x-59_y0 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-59_y0__tile-v3-noref__46149253758-1__a3.webp` |
| x-59_y3 | done | - | tile-v7-inland-noref | 2 of 3 | not reviewed | `x-59_y3__tile-v6__46171785104-1__a1.webp`<br>`x-59_y3__tile-v5__46150868468-1__a2.webp` |
| x-60_y3 | done | - | tile-v7-inland-noref | 2 of 3 | not reviewed | `x-60_y3__tile-v6__46171785104-1__a1.webp`<br>`x-60_y3__tile-v5__46150868468-1__a1.webp` |
| x-64_y0 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-64_y0__tile-v7-inland-noref__46706176635-1__a2.webp`<br>`x-64_y0__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x-64_y0__tile-v7-inland-noref__46215949452-1__a2.webp` |
| x-64_y-1 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-64_y-1__tile-v7-inland__46215949452-1__a2.webp` |
| x-64_y1 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-64_y1__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-64_y1__tile-v7-inland-noref__46706176635-1__a2.webp`<br>`x-64_y1__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x-64_y1__tile-v7-inland-noref__46215949452-1__a2.webp` |
| x-64_y-3 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-64_y-3__tile-v3__46152172336-1__a1.webp` |
| x-63_y4 | done | - | tile-v6 | 1 of 3 | not reviewed | `x-63_y4__tile-v6-noref__46215961043-1__a2.webp` |

## River and Atlantic Forest edge (`river-forest`)

Contact sheet: `qa/river-forest.jpg` (a tall area continues in `qa/river-forest-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/river-forest.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-2_y-3 | flagged | reference_copy, framing, seam | tile-v7-inland | 1 of 3 | not reviewed | `x-2_y-3__tile-v5__46154849540-1__a1.webp` |
| x2_y-17 | flagged | geometry | tile-v10-inland-noref | 6 of 6 | not reviewed | `x2_y-17__tile-v8-inland-noref__46748176775-1__a1.webp`<br>`x2_y-17__tile-v7-inland__46214671422-1__a1.webp`<br>`x2_y-17__tile-v7-inland__46183598435-1__a2.webp`<br>`x2_y-17__tile-v7-inland__46183598435-1__a1.webp`<br>`x2_y-17__tile-v7-inland-noref__46708606473-1__a2.webp`<br>`x2_y-17__tile-v7-inland-noref__46708606473-1__a1.webp`<br>`x2_y-17__tile-v6__46172215571-1__a1.webp`<br>`x2_y-17__tile-v6-noref__46172215571-1__a2.webp`<br>`x2_y-17__tile-v3__46159461168-1__a1.webp`<br>`x2_y-17__tile-v10-inland-noref__46793018573-1__a1.webp` |
| x23_y-2 | flagged | geometry | tile-v8-inland-noref | 4 of 4 | not reviewed | `x23_y-2__tile-v8-inland-noref__46992482395-1__a1.webp`<br>`x23_y-2__tile-v8-inland-noref__46737519280-1__a2.webp`<br>`x23_y-2__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x23_y-2__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x23_y-2__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x23_y-2__tile-v3-noref__46161663834-1__a3.webp`<br>`x23_y-2__tile-v10-inland-noref__46793018573-1__a2.webp` |
| x-28_y-6 | flagged | geometry | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-28_y-6__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-28_y-6__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-28_y-6__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-28_y-6__tile-v3-noref__46163896060-1__a2.webp`<br>`x-28_y-6__tile-v10-inland-noref__46792894293-1__a1.webp` |
| x-30_y-6 | flagged | geometry | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-30_y-6__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-30_y-6__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-30_y-6__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-30_y-6__tile-v3__46163896060-1__a1.webp` |
| x-1_y-4 | done | - | tile-v11-forest-noref | 8 of 8 | not reviewed | `x-1_y-4__tile-v8-inland-noref__46992482395-1__a2.webp`<br>`x-1_y-4__tile-v8-inland-noref__46992482395-1__a1.webp`<br>`x-1_y-4__tile-v8-inland-noref__46748176775-1__a2.webp`<br>`x-1_y-4__tile-v8-inland-noref__46748176775-1__a1.webp`<br>`x-1_y-4__tile-v7-inland__46214671422-1__a1.webp`<br>`x-1_y-4__tile-v7-inland__46185498114-1__a1.webp`<br>`x-1_y-4__tile-v7-inland-noref__46708606473-1__a2.webp`<br>`x-1_y-4__tile-v7-inland-noref__46708606473-1__a1.webp`<br>`x-1_y-4__tile-v7-inland-noref__46185498114-1__a2.webp`<br>`x-1_y-4__tile-v6__46172215571-1__a1.webp`<br>`x-1_y-4__tile-v6-noref__46172215571-1__a2.webp`<br>`x-1_y-4__tile-v3-noref__46154849540-1__a3.webp`<br>`x-1_y-4__tile-v10-inland-noref__46792878370-1__a2.webp`<br>`x-1_y-4__tile-v10-inland-noref__46792878370-1__a1.webp` |
| x-1_y-7 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x-1_y-7__tile-v9-inland__46778523148-1__a2.webp`<br>`x-1_y-7__tile-v9-inland__46778523148-1__a1.webp`<br>`x-1_y-7__tile-v8-inland-noref__46729643095-1__a2.webp`<br>`x-1_y-7__tile-v8-inland-noref__46729643095-1__a1.webp`<br>`x-1_y-7__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-1_y-7__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-1_y-7__tile-v3-noref__46154849540-1__a3.webp` |
| x-4_y-7 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-4_y-7__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-4_y-7__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-4_y-7__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-4_y-7__tile-v3__46155735719-1__a1.webp` |
| x-3_y-9 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-3_y-9__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-3_y-9__tile-v7-inland-noref__46706176635-1__a2.webp`<br>`x-3_y-9__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x-3_y-9__tile-v3__46155735719-1__a1.webp` |
| x-7_y-7 | done | - | tile-v8-inland-noref | 5 of 5 | not reviewed | `x-7_y-7__tile-v9-inland__46778523148-1__a2.webp`<br>`x-7_y-7__tile-v9-inland__46778523148-1__a1.webp`<br>`x-7_y-7__tile-v8-inland-noref__46729643095-1__a2.webp`<br>`x-7_y-7__tile-v8-inland-noref__46729643095-1__a1.webp`<br>`x-7_y-7__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-7_y-7__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-7_y-7__tile-v3-noref__46155735719-1__a3.webp`<br>`x-7_y-7__tile-v10-inland-noref__46792945067-1__a2.webp`<br>`x-7_y-7__tile-v10-inland-noref__46792945067-1__a1.webp` |
| x5_y-9 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x5_y-9__tile-v7-inland-noref__46706176635-1__a1.webp`<br>`x5_y-9__tile-v3__46156909973-1__a1.webp` |
| x10_y-5 | done | - | tile-v7-inland-noref | 2 of 3 | not reviewed | `x10_y-5__tile-v7-inland__46189566809-1__a1.webp`<br>`x10_y-5__tile-v3__46156909973-1__a1.webp` |
| x-8_y-7 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-8_y-7__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-8_y-7__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-8_y-7__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-8_y-7__tile-v5__46156909973-1__a3.webp` |
| x1_y-16 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x1_y-16__tile-v6__46172215571-1__a2.webp`<br>`x1_y-16__tile-v6__46172215571-1__a1.webp`<br>`x1_y-16__tile-v5__46156909973-1__a1.webp` |
| x3_y-16 | done | - | tile-v10-inland-noref | 5 of 5 | not reviewed | `x3_y-16__tile-v8-inland-noref__46748176775-1__a1.webp`<br>`x3_y-16__tile-v7-inland__46185498114-1__a1.webp`<br>`x3_y-16__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x3_y-16__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x3_y-16__tile-v7-inland-noref__46185498114-1__a2.webp`<br>`x3_y-16__tile-v6__46171806724-1__a1.webp`<br>`x3_y-16__tile-v6-noref__46171806724-1__a2.webp`<br>`x3_y-16__tile-v3__46159461168-1__a1.webp` |
| x3_y-17 | done | - | tile-v10-inland-noref | 5 of 5 | not reviewed | `x3_y-17__tile-v8-inland-noref__46748176775-1__a1.webp`<br>`x3_y-17__tile-v7-inland__46185498114-1__a1.webp`<br>`x3_y-17__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x3_y-17__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x3_y-17__tile-v7-inland-noref__46185498114-1__a2.webp`<br>`x3_y-17__tile-v6__46172215571-1__a1.webp`<br>`x3_y-17__tile-v6-noref__46172215571-1__a2.webp`<br>`x3_y-17__tile-v3__46159461168-1__a2.webp` |
| x4_y-17 | done | - | tile-v7-inland-noref | 3 of 3 | not reviewed | `x4_y-17__tile-v7-inland__46185498114-1__a2.webp`<br>`x4_y-17__tile-v7-inland__46185498114-1__a1.webp`<br>`x4_y-17__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x4_y-17__tile-v6__46172215571-1__a1.webp`<br>`x4_y-17__tile-v6-noref__46172215571-1__a2.webp`<br>`x4_y-17__tile-v3__46159461168-1__a2.webp` |
| x18_y-5 | done | - | tile-v7-inland | 2 of 3 | not reviewed | `x18_y-5__tile-v7-inland__46183598435-1__a1.webp`<br>`x18_y-5__tile-v6__46171806724-1__a2.webp`<br>`x18_y-5__tile-v6__46171806724-1__a1.webp`<br>`x18_y-5__tile-v3__46159461168-1__a1.webp` |
| x17_y-6 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x17_y-6__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x17_y-6__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x17_y-6__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x17_y-6__tile-v6__46171806724-1__a1.webp`<br>`x17_y-6__tile-v6-noref__46171806724-1__a2.webp`<br>`x17_y-6__tile-v3__46159461168-1__a1.webp`<br>`x17_y-6__tile-v10-inland-noref__46792999681-1__a1.webp` |
| x-13_y-10 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x-13_y-10__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-13_y-10__tile-v7-inland__46189566809-1__a1.webp`<br>`x-13_y-10__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-13_y-10__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-13_y-10__tile-v7-inland-noref__46189566809-1__a2.webp`<br>`x-13_y-10__tile-v3__46161663834-1__a1.webp` |
| x22_y-3 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x22_y-3__tile-v8-inland-noref__46737553475-1__a2.webp`<br>`x22_y-3__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x22_y-3__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x22_y-3__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x22_y-3__tile-v3-noref__46161663834-1__a3.webp`<br>`x22_y-3__tile-v10-inland-noref__46793018573-1__a1.webp` |
| x23_y-3 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x23_y-3__tile-v8-inland-noref__46737519280-1__a2.webp`<br>`x23_y-3__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x23_y-3__tile-v7-inland__46189566809-1__a1.webp`<br>`x23_y-3__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x23_y-3__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x23_y-3__tile-v7-inland-noref__46189566809-1__a2.webp`<br>`x23_y-3__tile-v3-noref__46161663834-1__a3.webp` |
| x24_y-3 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x24_y-3__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x24_y-3__tile-v7-inland__46189566809-1__a2.webp`<br>`x24_y-3__tile-v7-inland__46189566809-1__a1.webp`<br>`x24_y-3__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x24_y-3__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x24_y-3__tile-v3__46161663834-1__a1.webp` |
| x-22_y-5 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x-22_y-5__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-22_y-5__tile-v7-inland__46189566809-1__a1.webp`<br>`x-22_y-5__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-22_y-5__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-22_y-5__tile-v7-inland-noref__46189566809-1__a2.webp`<br>`x-22_y-5__tile-v3__46161663834-1__a1.webp` |
| x-21_y-6 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-21_y-6__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-21_y-6__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-21_y-6__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-21_y-6__tile-v3__46161663834-1__a1.webp`<br>`x-21_y-6__tile-v10-inland-noref__46792878370-1__a1.webp` |
| x-24_y-5 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-24_y-5__tile-v8-inland-noref__46737519280-1__a2.webp`<br>`x-24_y-5__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-24_y-5__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-24_y-5__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-24_y-5__tile-v3-noref__46162839820-1__a2.webp` |
| x-25_y-5 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-25_y-5__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-25_y-5__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-25_y-5__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-25_y-5__tile-v3__46162839820-1__a1.webp` |
| x-24_y-6 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-24_y-6__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-24_y-6__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-24_y-6__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-24_y-6__tile-v3-noref__46162839820-1__a2.webp` |
| x-25_y-6 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-25_y-6__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-25_y-6__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-25_y-6__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-25_y-6__tile-v3-noref__46162839820-1__a2.webp` |
| x-28_y-5 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x-28_y-5__tile-v8-inland-noref__46737553475-1__a1.webp`<br>`x-28_y-5__tile-v7-inland-noref__46706149890-1__a2.webp`<br>`x-28_y-5__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-28_y-5__tile-v3-noref__46162839820-1__a3.webp` |
| x-29_y-5 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x-29_y-5__tile-v8-inland-noref__46737519280-1__a2.webp`<br>`x-29_y-5__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-29_y-5__tile-v7-inland__46189566809-1__a1.webp`<br>`x-29_y-5__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-29_y-5__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-29_y-5__tile-v7-inland-noref__46189566809-1__a2.webp`<br>`x-29_y-5__tile-v3__46162839820-1__a1.webp` |
| x-29_y-6 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x-29_y-6__tile-v8-inland-noref__46737519280-1__a1.webp`<br>`x-29_y-6__tile-v7-inland__46189566809-1__a1.webp`<br>`x-29_y-6__tile-v7-inland-noref__46706122689-1__a2.webp`<br>`x-29_y-6__tile-v7-inland-noref__46706122689-1__a1.webp`<br>`x-29_y-6__tile-v7-inland-noref__46189566809-1__a2.webp`<br>`x-29_y-6__tile-v3__46163896060-1__a2.webp` |
| x-31_y-6 | done | - | tile-v7-inland-noref | 1 of 3 | not reviewed | `x-31_y-6__tile-v7-inland-noref__46706149890-1__a1.webp`<br>`x-31_y-6__tile-v3__46163896060-1__a3.webp` |
| x-48_y-5 | done | - | tile-v7-inland-noref | 1 of 3 | not reviewed | `x-48_y-5__tile-v3__46165145491-1__a1.webp` |

## Rest of the map rectangle (`outer`)

Contact sheet: `qa/outer.jpg` (a tall area continues in `qa/outer-2.jpg` and so on) in the private source bucket; open it with `node pipeline/sourcesync.mjs presign qa/outer.jpg` (docs/source-bucket.md).

| Cell | Status | Reasons | Prompt | Re-rolls | Review | Candidates kept |
|---|---|---|---|---|---|---|
| x-6_y-9 | flagged | - | tile-v8-inland-noref | 3 of 3 | reject: tile-v6 drew the style reference's beach here; back to the earlier candidate (#149) | `x-6_y-9__tile-v6__46991685241-1__a2.webp`<br>`x-6_y-9__tile-v6__46991685241-1__a1.webp`<br>`x-6_y-9__tile-v6__46988041912-1__a2.webp`<br>`x-6_y-9__tile-v6__46988041912-1__a1.webp`<br>`x-6_y-9__tile-v10-inland-noref__46792927441-1__a1.webp` |
| x-5_y-10 | flagged | - | tile-v8-inland-noref | 3 of 3 | reject: tile-v6 drew the style reference's beach here; back to the earlier candidate (#149) | `x-5_y-10__tile-v6__46991685241-1__a2.webp`<br>`x-5_y-10__tile-v6__46991685241-1__a1.webp`<br>`x-5_y-10__tile-v6__46988041912-1__a2.webp`<br>`x-5_y-10__tile-v6__46988041912-1__a1.webp`<br>`x-5_y-10__tile-v10-inland-noref__46792910908-1__a1.webp` |
| x0_y-16 | flagged | - | tile-v8-inland-noref | 3 of 3 | reject: tile-v6 drew the style reference's beach here; back to the earlier candidate (#149) | `x0_y-16__tile-v6__46991685241-1__a1.webp`<br>`x0_y-16__tile-v6__46988076506-1__a1.webp`<br>`x0_y-16__tile-v10-inland-noref__46792962284-1__a1.webp` |
| x-5_y-7 | flagged | framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-7__tile-v8-inland-noref__46736696798-1__a1.webp`<br>`x-5_y-7__tile-v10-inland-noref__46792927441-1__a2.webp` |
| x-5_y-8 | flagged | geometry, framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-8__tile-v8-inland-noref__46736696798-1__a1.webp`<br>`x-5_y-8__tile-v10-inland-noref__46792927441-1__a1.webp` |
| x-5_y-9 | flagged | framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-9__tile-v8-inland-noref__46736696798-1__a1.webp`<br>`x-5_y-9__tile-v10-inland-noref__46792927441-1__a1.webp` |
| x-2_y-12 | flagged | geometry | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-12__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-2_y-12__tile-v10-inland-noref__46792894293-1__a2.webp` |
| x-5_y-12 | flagged | geometry | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-12__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-10_y-10 | flagged | geometry, framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-10__tile-v8-inland-noref__46747545884-1__a2.webp`<br>`x-10_y-10__tile-v10-inland-noref__46792861873-1__a1.webp` |
| x8_y-12 | flagged | geometry | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-12__tile-v8-inland-noref__46747545884-1__a1.webp`<br>`x8_y-12__tile-v10-inland-noref__46793053472-1__a2.webp` |
| x17_y-7 | flagged | geometry | tile-v10-inland-noref | 1 of 3 | not reviewed | `x17_y-7__tile-v8-inland-noref__46747623490-1__a1.webp`<br>`x17_y-7__tile-v10-inland-noref__46792999681-1__a1.webp` |
| x17_y-9 | flagged | geometry, framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x17_y-9__tile-v8-inland-noref__46747676290-1__a1.webp`<br>`x17_y-9__tile-v10-inland-noref__46793018573-1__a2.webp` |
| x16_y-10 | flagged | geometry | tile-v10-inland-noref | 1 of 3 | not reviewed | `x16_y-10__tile-v8-inland-noref__46747676290-1__a1.webp`<br>`x16_y-10__tile-v10-inland-noref__46792999681-1__a2.webp` |
| x-23_y-7 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x20_y-10 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x17_y-13 | flagged | geometry | tile-v11-forest-noref | 3 of 3 | not reviewed | `x17_y-13__tile-v8-inland-noref__46976348903-1__a1.webp`<br>`x17_y-13__tile-v11-forest-noref__47003848998-1__a2.webp`<br>`x17_y-13__tile-v10-inland-noref__46974051012-1__a2.webp`<br>`x17_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x17_y-13__tile-v10-inland-noref__46817993092-1__a2.webp` |
| x-23_y-8 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x18_y-13 | flagged | geometry | tile-v11-forest-noref | 4 of 4 | not reviewed | `x18_y-13__tile-v8-inland-noref__46991685241-1__a2.webp`<br>`x18_y-13__tile-v8-inland-noref__46991685241-1__a1.webp`<br>`x18_y-13__tile-v8-inland-noref__46988076506-1__a2.webp`<br>`x18_y-13__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x18_y-13__tile-v11-forest-noref__47003848998-1__a2.webp`<br>`x18_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x18_y-13__tile-v10-inland-noref__46818009292-1__a2.webp` |
| x-25_y-7 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x24_y-8 | flagged | framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-20_y-12 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-26_y-7 | flagged | framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-24_y-9 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x24_y-9 | flagged | framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-21_y-12 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x26_y-8 | flagged | seam | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-25_y-11 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x33_y-4 | flagged | framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x30_y-7 | flagged | seam | tile-v8-inland-noref | 2 of 3 | not reviewed | `x30_y-7__tile-v8-inland-noref__46991685241-1__a2.webp`<br>`x30_y-7__tile-v8-inland-noref__46988076506-1__a2.webp`<br>`x30_y-7__tile-v10-inland-noref__46818092309-1__a2.webp` |
| x-27_y-10 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x31_y-7 | flagged | seam | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x30_y-8 | flagged | seam | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-28_y-10 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-26_y-13 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-32_y-9 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-31_y-10 | flagged | geometry | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-31_y-10__tile-v10-inland-noref__46974051012-1__a2.webp`<br>`x-31_y-10__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-31_y-10__tile-v10-inland-noref__46863306503-1__a2.webp` |
| x-26_y-15 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-31_y-11 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-32_y-11 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x31_y-12 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-28_y-15 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-29_y-16 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-29_y-17 | flagged | framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x30_y-17 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-36_y-12 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-37_y-12 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x32_y-17 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-34_y-16 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-35_y-17 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-41_y-13 | flagged | geometry, framing | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-37_y-17 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-49_y-6 | flagged | seam | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-38_y-17 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-43_y-15 | flagged | geometry, framing | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-43_y-15__tile-v10-inland-noref__46897854983-1__a1.webp` |
| x-43_y-17 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-49_y-12 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-53_y-13 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x-62_y-13 | flagged | geometry | tile-v10-inland-noref | 0 of 3 | not reviewed | - |
| x0_y-6 | done | - | tile-v10-inland-noref | 4 of 4 | not reviewed | `x0_y-6__tile-v9b-inland__46784194750-1__a1.webp`<br>`x0_y-6__tile-v9-inland__46778523148-1__a2.webp`<br>`x0_y-6__tile-v9-inland__46778523148-1__a1.webp`<br>`x0_y-6__tile-v8-inland-noref__46729643095-1__a1.webp`<br>`x0_y-6__tile-v6__46711184387-1__a2.webp` |
| x0_y-7 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x0_y-7__tile-v9-inland__46778523148-1__a1.webp`<br>`x0_y-7__tile-v8-inland-noref__46778523148-1__a2.webp`<br>`x0_y-7__tile-v8-inland-noref__46729643095-1__a1.webp`<br>`x0_y-7__tile-v7-inland-noref__46711184387-1__a2.webp` |
| x-6_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-7__tile-v8-inland-noref__46736696798-1__a2.webp` |
| x-4_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-9__tile-v8-inland-noref__46736696798-1__a1.webp`<br>`x-4_y-9__tile-v10-inland-noref__46792910908-1__a1.webp` |
| x3_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x3_y-10__tile-v8-inland-noref__46736696798-1__a1.webp` |
| x-2_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-11__tile-v8-inland-noref__46736696798-1__a1.webp` |
| x8_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-6__tile-v8-inland-noref__46736696798-1__a1.webp` |
| x7_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-7__tile-v8-inland-noref__46736696798-1__a1.webp` |
| x-6_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-8__tile-v8-inland-noref__46736696798-1__a1.webp`<br>`x-6_y-8__tile-v10-inland-noref__46792927441-1__a1.webp` |
| x-4_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-10__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-4_y-10__tile-v10-inland-noref__46792910908-1__a1.webp` |
| x4_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x4_y-10__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-3_y-11 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-3_y-11__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-3_y-11__tile-v10-inland-noref__46792894293-1__a1.webp` |
| x3_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x3_y-11__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x9_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-6__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x8_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-7__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-7_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-8__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-7_y-8__tile-v10-inland-noref__46792945067-1__a1.webp` |
| x7_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-8__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x6_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x6_y-9__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x5_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x5_y-10__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x5_y-10__tile-v10-inland-noref__46793036235-1__a1.webp` |
| x-4_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-11__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-4_y-11__tile-v10-inland-noref__46792910908-1__a1.webp` |
| x4_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x4_y-11__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-3_y-12 | done | - | tile-v10-inland-noref | 2 of 3 | not reviewed | `x-3_y-12__tile-v8-inland-noref__46736731766-1__a1.webp`<br>`x-3_y-12__tile-v10-inland-noref__46792894293-1__a2.webp`<br>`x-3_y-12__tile-v10-inland-noref__46792894293-1__a1.webp` |
| x3_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x3_y-12__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-2_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-13__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-1_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-1_y-14__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x10_y-6 | done | - | tile-v10-inland-noref | 2 of 3 | not reviewed | `x10_y-6__tile-v9-inland__46778523148-1__a1.webp`<br>`x10_y-6__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x9_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-7__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-8_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-8__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x8_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-8__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x-7_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-9__tile-v8-inland-noref__46736731766-1__a1.webp` |
| x7_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-9__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-6_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-10__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x6_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x6_y-10__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-5_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-11__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x5_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x5_y-11__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-4_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-12__tile-v8-inland-noref__46736763858-1__a1.webp`<br>`x-4_y-12__tile-v10-inland-noref__46792910908-1__a1.webp` |
| x4_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x4_y-12__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-3_y-13 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-3_y-13__tile-v8-inland-noref__46736763858-1__a1.webp`<br>`x-3_y-13__tile-v10-inland-noref__46792894293-1__a2.webp`<br>`x-3_y-13__tile-v10-inland-noref__46792894293-1__a1.webp` |
| x-2_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-14__tile-v8-inland-noref__46736763858-1__a2.webp` |
| x-1_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-1_y-15__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x11_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-6__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x10_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-7__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-9_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-8__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x9_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-8__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-8_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-9__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x8_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-9__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-7_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-10__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x7_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-10__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-6_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-11__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x6_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x6_y-11__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x5_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x5_y-12__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-4_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-13__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x4_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x4_y-13__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-3_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-3_y-14__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-2_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-15__tile-v8-inland-noref__46736763858-1__a1.webp` |
| x-1_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-1_y-16__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x0_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x0_y-17__tile-v8-inland-noref__46736798039-1__a1.webp`<br>`x0_y-17__tile-v10-inland-noref__46792962284-1__a1.webp` |
| x12_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-6__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x11_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-7__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-10_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-8__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x10_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-8__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-9_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-9__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x9_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-9__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-8_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-10__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x8_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-10__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-7_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-11__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x7_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-11__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-6_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-12__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x6_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x6_y-12__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-5_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-13__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x5_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x5_y-13__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-4_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-14__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-3_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-3_y-15__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-2_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-16__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x-1_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-1_y-17__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x1_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x1_y-17__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x12_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-7__tile-v8-inland-noref__46736798039-1__a1.webp` |
| x11_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-8__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-10_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-9__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x10_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-9__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-9_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-10__tile-v8-inland-noref__46747545884-1__a2.webp` |
| x9_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-10__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-8_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-11__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x8_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-11__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-7_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-12__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x7_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-12__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-6_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-13__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x6_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x6_y-13__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-5_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-14__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-4_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-15__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-3_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-3_y-16__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-2_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-2_y-17__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x13_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-7__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x12_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-8__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x11_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-9__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x10_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-10__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-9_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-11__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x9_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-11__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-8_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-12__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x-7_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-13__tile-v8-inland-noref__46747545884-1__a1.webp` |
| x7_y-13 | done | - | tile-v10-inland-noref | 2 of 3 | not reviewed | `x7_y-13__tile-v8-inland-noref__46747545884-1__a1.webp`<br>`x7_y-13__tile-v10-inland-noref__46793053472-1__a1.webp` |
| x-6_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-14__tile-v8-inland-noref__46747572219-1__a2.webp` |
| x-5_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-15__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-4_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-16__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-3_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-3_y-17__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x14_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x14_y-7__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x13_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-8__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x12_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-9__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-11_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-10__tile-v8-inland-noref__46747597976-1__a2.webp` |
| x11_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-10__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-10_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-11__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x10_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-11__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-9_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-12__tile-v8-inland-noref__46747572219-1__a2.webp`<br>`x-9_y-12__tile-v10-inland-noref__46792945067-1__a1.webp` |
| x9_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-12__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-8_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-13__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x8_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-13__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-7_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-14__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x7_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-14__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-6_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-15__tile-v8-inland-noref__46747572219-1__a2.webp` |
| x-5_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-16__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x-4_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-4_y-17__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x15_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x15_y-7__tile-v8-inland-noref__46747572219-1__a1.webp` |
| x14_y-8 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x14_y-8__tile-v8-inland-noref__46747572219-1__a1.webp`<br>`x14_y-8__tile-v10-inland-noref__46792999681-1__a2.webp`<br>`x14_y-8__tile-v10-inland-noref__46792999681-1__a1.webp` |
| x13_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-9__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x12_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-10__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-11_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-11__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x11_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-11__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-10_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-12__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x10_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-12__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-9_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-13__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x9_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-13__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-8_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-14__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x8_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-14__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-7_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-15__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x7_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-15__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-6_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-16__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-5_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-5_y-17__tile-v8-inland-noref__46747597976-1__a1.webp`<br>`x-5_y-17__tile-v10-inland-noref__46792927441-1__a1.webp` |
| x16_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x16_y-7__tile-v8-inland-noref__46747597976-1__a2.webp`<br>`x16_y-7__tile-v10-inland-noref__46792999681-1__a1.webp` |
| x15_y-8 | done | - | tile-v10-inland-noref | 3 of 3 | not reviewed | `x15_y-8__tile-v9b-inland__46784194750-1__a1.webp`<br>`x15_y-8__tile-v9-inland__46778523148-1__a1.webp`<br>`x15_y-8__tile-v8-inland-noref__46778523148-1__a2.webp`<br>`x15_y-8__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x14_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x14_y-9__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x13_y-10 | done | - | tile-v10-inland-nb | 2 of 3 | not reviewed | `x13_y-10__tile-v8-inland-noref__46747597976-1__a1.webp`<br>`x13_y-10__tile-v10-inland-noref__46792231420-1__a1.webp` |
| x-12_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-12_y-11__tile-v8-inland-noref__46747597976-1__a1.webp`<br>`x-12_y-11__tile-v10-inland-noref__46792861873-1__a1.webp` |
| x12_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-11__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-11_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-12__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x11_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-12__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-10_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-13__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x10_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-13__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x-9_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-14__tile-v8-inland-noref__46747597976-1__a1.webp` |
| x9_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-14__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-8_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-15__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x8_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-15__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-7_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-16__tile-v8-inland-noref__46747623490-1__a1.webp`<br>`x-7_y-16__tile-v10-inland-noref__46792945067-1__a1.webp` |
| x7_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-16__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-6_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-6_y-17__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x18_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x18_y-6__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x16_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x16_y-8__tile-v8-inland-noref__46747623490-1__a2.webp` |
| x15_y-9 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x15_y-9__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x15_y-9__tile-v8-inland-noref__46747623490-1__a2.webp`<br>`x15_y-9__tile-v10-inland-noref__46792999681-1__a2.webp`<br>`x15_y-9__tile-v10-inland-noref__46792999681-1__a1.webp` |
| x14_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x14_y-10__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-13_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-13_y-11__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x13_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-11__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-12_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-12_y-12__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x12_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-12__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-11_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-13__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x11_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-13__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-10_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-14__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x10_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-14__tile-v8-inland-noref__46747623490-1__a2.webp` |
| x-9_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-15__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x9_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-15__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-8_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-16__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x8_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-16__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x-7_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-7_y-17__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x7_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x7_y-17__tile-v8-inland-noref__46747623490-1__a1.webp` |
| x19_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x19_y-6__tile-v8-inland-noref__46747648764-1__a2.webp` |
| x-18_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-18_y-7__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x18_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x18_y-7__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x17_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x17_y-8__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x16_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x16_y-9__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x15_y-10 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x15_y-10__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-14_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-14_y-11__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x14_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x14_y-11__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-13_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-13_y-12__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x13_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-12__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-12_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-12_y-13__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x12_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-13__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-11_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-14__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x11_y-14 | done | - | tile-v10-inland-nb | 2 of 3 | not reviewed | `x11_y-14__tile-v8-inland-noref__46747648764-1__a1.webp`<br>`x11_y-14__tile-v10-inland-noref__46792231420-1__a1.webp` |
| x-10_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-15__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x10_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-15__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-9_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-9_y-16__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x9_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-16__tile-v8-inland-noref__46747648764-1__a1.webp`<br>`x9_y-16__tile-v10-inland-noref__46793070946-1__a1.webp` |
| x-8_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-8_y-17__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x8_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x8_y-17__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x20_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x20_y-6__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x-19_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-19_y-7__tile-v8-inland-noref__46747648764-1__a1.webp` |
| x19_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x19_y-7__tile-v8-inland-noref__46747648764-1__a1.webp`<br>`x19_y-7__tile-v10-inland-noref__46793018573-1__a1.webp` |
| x-18_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-18_y-8__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x18_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x18_y-8__tile-v8-inland-noref__46747676290-1__a1.webp`<br>`x18_y-8__tile-v10-inland-noref__46793018573-1__a1.webp` |
| x-17_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-17_y-9__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-15_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-15_y-11__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x15_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x15_y-11__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-14_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-14_y-12__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x14_y-12 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x14_y-12__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-13_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-13_y-13__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x13_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x13_y-13__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-12_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-12_y-14__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x12_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x12_y-14__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-11_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-11_y-15__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x11_y-15 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x11_y-15__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-10_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-10_y-16__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x10_y-16 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x10_y-16__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-9_y-17 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-9_y-17__tile-v8-inland-noref__46747676290-1__a1.webp`<br>`x-9_y-17__tile-v10-inland-noref__46792962284-1__a1.webp` |
| x9_y-17 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x9_y-17__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x23_y-4 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x23_y-4__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x22_y-5 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x22_y-5__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x21_y-6 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x21_y-6__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-20_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-20_y-7__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x20_y-7 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x20_y-7__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x-19_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-19_y-8__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x19_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x19_y-8__tile-v8-inland-noref__46747676290-1__a1.webp` |
| x20_y-9 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x20_y-9__tile-v10-inland-noref__46817959642-1__a1.webp` |
| x19_y-11 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x19_y-11__tile-v10-inland-noref__46817993092-1__a1.webp` |
| x-22_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-22_y-9__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-22_y-9__tile-v10-inland-noref__46817993092-1__a2.webp` |
| x-23_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-23_y-9__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-23_y-9__tile-v10-inland-noref__46818009292-1__a1.webp` |
| x22_y-10 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x22_y-10__tile-v10-inland-noref__46818009292-1__a1.webp` |
| x18_y-14 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x18_y-14__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x18_y-14__tile-v10-inland-noref__46818025558-1__a1.webp` |
| x17_y-15 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x17_y-15__tile-v10-inland-noref__46818025558-1__a1.webp` |
| x-23_y-10 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-23_y-10__tile-v10-inland-noref__46974051012-1__a2.webp`<br>`x-23_y-10__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-23_y-10__tile-v10-inland-noref__46818025558-1__a2.webp` |
| x-27_y-7 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-27_y-7__tile-v10-inland-noref__46818042438-1__a1.webp` |
| x-28_y-7 | done | - | tile-v11-forest-noref | 3 of 3 | not reviewed | `x-28_y-7__tile-v8-inland-noref__46976348903-1__a1.webp`<br>`x-28_y-7__tile-v10-inland-noref__46974051012-1__a2.webp`<br>`x-28_y-7__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-28_y-7__tile-v10-inland-noref__46818059107-1__a1.webp` |
| x-28_y-8 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-28_y-8__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-28_y-8__tile-v10-inland-noref__46818076144-1__a2.webp` |
| x23_y-14 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x23_y-14__tile-v10-inland-noref__46863239930-1__a1.webp` |
| x-27_y-11 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-27_y-11__tile-v10-inland-noref__46863239930-1__a1.webp` |
| x33_y-6 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x33_y-6__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x33_y-6__tile-v10-inland-noref__46863262421-1__a1.webp` |
| x-30_y-9 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-30_y-9__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-30_y-9__tile-v10-inland-noref__46863262421-1__a2.webp` |
| x-28_y-11 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-28_y-11__tile-v10-inland-noref__46863262421-1__a1.webp` |
| x-27_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x-27_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-27_y-13__tile-v10-inland-noref__46863306503-1__a1.webp` |
| x-26_y-14 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-26_y-14__tile-v8-inland-noref__46991685241-1__a1.webp`<br>`x-26_y-14__tile-v8-inland-noref__46988041912-1__a2.webp`<br>`x-26_y-14__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-26_y-14__tile-v10-inland-noref__46863306503-1__a1.webp` |
| x-27_y-14 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-27_y-14__tile-v10-inland-noref__46974051012-1__a2.webp`<br>`x-27_y-14__tile-v10-inland-noref__46863330345-1__a1.webp` |
| x-29_y-13 | done | - | tile-v8-inland-noref | 3 of 3 | not reviewed | `x-29_y-13__tile-v8-inland-noref__46988076506-1__a2.webp`<br>`x-29_y-13__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-29_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-29_y-13__tile-v10-inland-noref__46863354718-1__a2.webp` |
| x-37_y-9 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-37_y-9__tile-v10-inland-noref__46863423298-1__a1.webp` |
| x-31_y-15 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-31_y-15__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-31_y-15__tile-v10-inland-noref__46863446373-1__a2.webp` |
| x34_y-13 | done | - | tile-v10-inland-noref | 1 of 3 | not reviewed | `x34_y-13__tile-v10-inland-noref__46863446373-1__a2.webp` |
| x33_y-14 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x33_y-14__tile-v8-inland-noref__46988041912-1__a2.webp`<br>`x33_y-14__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x33_y-14__tile-v10-inland-noref__46863446373-1__a1.webp` |
| x-35_y-13 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-35_y-13__tile-v10-inland-noref__46863469604-1__a2.webp` |
| x-39_y-10 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-39_y-10__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-39_y-10__tile-v10-inland-noref__46863495045-1__a1.webp` |
| x-40_y-10 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-40_y-10__tile-v8-inland-noref__46991685241-1__a1.webp`<br>`x-40_y-10__tile-v8-inland-noref__46988041912-1__a2.webp`<br>`x-40_y-10__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-40_y-10__tile-v10-inland-noref__46863495045-1__a1.webp` |
| x-37_y-13 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-37_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-37_y-13__tile-v10-inland-noref__46897743357-1__a2.webp` |
| x36_y-15 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x36_y-15__tile-v10-inland-noref__46897743357-1__a2.webp` |
| x-40_y-12 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-40_y-12__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-40_y-12__tile-v10-inland-noref__46897770500-1__a1.webp` |
| x40_y-12 | done | - | tile-v8-inland-noref | 3 of 3 | not reviewed | `x40_y-12__tile-v6__46991685241-1__a2.webp`<br>`x40_y-12__tile-v6__46991685241-1__a1.webp`<br>`x40_y-12__tile-v6__46988076506-1__a2.webp`<br>`x40_y-12__tile-v6__46988076506-1__a1.webp`<br>`x40_y-12__tile-v10-inland-noref__46897770500-1__a1.webp` |
| x-39_y-13 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-39_y-13__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-39_y-13__tile-v10-inland-noref__46897770500-1__a1.webp` |
| x-38_y-14 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-38_y-14__tile-v10-inland-noref__46897770500-1__a2.webp` |
| x-41_y-12 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-41_y-12__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-41_y-12__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-41_y-12__tile-v10-inland-noref__46897770500-1__a1.webp` |
| x-45_y-9 | done | - | tile-v11-forest-noref | 3 of 3 | not reviewed | `x-45_y-9__tile-v8-inland-noref__46991685241-1__a2.webp`<br>`x-45_y-9__tile-v8-inland-noref__46991685241-1__a1.webp`<br>`x-45_y-9__tile-v8-inland-noref__46988041912-1__a2.webp`<br>`x-45_y-9__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-45_y-9__tile-v10-inland-noref__46897799350-1__a1.webp` |
| x-40_y-15 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-40_y-15__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-40_y-15__tile-v10-inland-noref__46897827619-1__a2.webp` |
| x-42_y-14 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-42_y-14__tile-v10-inland-noref__46897827619-1__a1.webp` |
| x-40_y-16 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-40_y-16__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-40_y-16__tile-v10-inland-noref__46897827619-1__a1.webp` |
| x-39_y-17 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-39_y-17__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-39_y-17__tile-v10-inland-noref__46897827619-1__a2.webp` |
| x-50_y-7 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-50_y-7__tile-v10-inland-noref__46897854983-1__a1.webp` |
| x-46_y-11 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-46_y-11__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-46_y-11__tile-v10-inland-noref__46897854983-1__a2.webp` |
| x-43_y-14 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-43_y-14__tile-v10-inland-noref__46897854983-1__a1.webp` |
| x-41_y-17 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-41_y-17__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-41_y-17__tile-v10-inland-noref__46897854983-1__a2.webp` |
| x-42_y-17 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-42_y-17__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-42_y-17__tile-v10-inland-noref__46910792815-1__a2.webp` |
| x-50_y-10 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-50_y-10__tile-v10-inland-noref__46910792815-1__a2.webp` |
| x-48_y-12 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-48_y-12__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-48_y-12__tile-v10-inland-noref__46910792815-1__a1.webp` |
| x-47_y-13 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-47_y-13__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-47_y-13__tile-v10-inland-noref__46910792815-1__a2.webp` |
| x-53_y-9 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-53_y-9__tile-v10-inland-noref__46910830073-1__a1.webp` |
| x-51_y-11 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-51_y-11__tile-v10-inland-noref__46910830073-1__a1.webp` |
| x-55_y-10 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-55_y-10__tile-v8-inland-noref__46988041912-1__a2.webp`<br>`x-55_y-10__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-55_y-10__tile-v10-inland-noref__46910866170-1__a1.webp` |
| x-55_y-11 | done | - | tile-v11-forest-noref | 3 of 3 | not reviewed | `x-55_y-11__tile-v8-inland-noref__46976348903-1__a1.webp`<br>`x-55_y-11__tile-v10-inland-noref__46974051012-1__a1.webp`<br>`x-55_y-11__tile-v10-inland-noref__46921488895-1__a1.webp` |
| x-54_y-14 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-54_y-14__tile-v8-inland-noref__46988041912-1__a1.webp`<br>`x-54_y-14__tile-v10-inland-noref__46921525902-1__a1.webp` |
| x-55_y-14 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-55_y-14__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-55_y-14__tile-v10-inland-noref__46921525902-1__a1.webp` |
| x-63_y-14 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-63_y-14__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-63_y-14__tile-v10-inland-noref__46921600002-1__a1.webp` |
| x-63_y-15 | done | - | tile-v8-inland-noref | 1 of 3 | not reviewed | `x-63_y-15__tile-v8-inland-noref__46991685241-1__a1.webp`<br>`x-63_y-15__tile-v10-inland-noref__46921600002-1__a1.webp` |
| x-64_y-15 | done | - | tile-v8-inland-noref | 2 of 3 | not reviewed | `x-64_y-15__tile-v8-inland-noref__46988076506-1__a1.webp`<br>`x-64_y-15__tile-v10-inland-noref__46921632423-1__a1.webp` |

Attribution: 3D base data: Google. Image model: xAI Grok Imagine. Map overlay: © OpenStreetMap contributors, ODbL.
