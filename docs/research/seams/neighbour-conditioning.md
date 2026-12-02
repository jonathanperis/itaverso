# Neighbour conditioning test (#126)

This is the ADR-003 open question: does sending the already-drawn neighbours to `grok-imagine-image-2.0` as an extra input reduce seam differences?

## Setup (2026-12-02)

- **Variant tested:** the cheaper one from ADR-003. The finished neighbours' 128 px overlap strips are pasted into one 1024 px composite on neutral grey (`neighbourContext` in `pipeline/seams.mjs`). The composite is sent as one extra input. Prompt `tile-v10-inland-nb` is `tile-v10-inland-noref` plus a paragraph asking the model to continue the neighbours' colours and edges and never copy the grey.
- **Control:** the same cells drawn with `tile-v10-inland-noref` and no extra input.
- **Cells:** `x13_y-10` (8 finished neighbours) and `x11_y-14` (7), both in the `outer` forest.
- **Runs:** [46792231420](https://github.com/jonathanperis/itaverso/actions/runs/46792231420) (control) and [46792253087](https://github.com/jonathanperis/itaverso/actions/runs/46792253087) (conditioned), 1 attempt per cell, 4 xAI images in total. The candidates are kept in the private source bucket (`tiles/outer/history/`); only stylized pixels are compared.
- **Metric:** the seam fields of the ledger's `checks` rows. `mad_before` is the mean absolute RGB difference in the overlap with the neighbours before tone matching. `tone_mad` is the same at 32 px blocks.

## Result

| cell | prompt | overlap MAD | after tone match | 32 px tone MAD (before → after) |
|---|---|---|---|---|
| x13_y-10 | control | 33.2 | 31.7 | 7.6 → 6.3 |
| x13_y-10 | **conditioned** | **29.8** | 31.3 | 9.4 → 8.1 |
| x11_y-14 | control | 30.2 | 29.8 | 10.5 → 8.9 |
| x11_y-14 | **conditioned** | **26.8** | 26.0 | 10.7 → 7.0 |

- **Overlap MAD:** conditioning lowers it by 3.4 on each cell, about 11 %. The pass criterion is a drop from about 30 to **under 15**, and both conditioned cells are still near 27–30.
- **Tone (32 px blocks):** it is no better with conditioning. After the free tone match, both variants land at 6–9.
- Both variants passed the automatic checks, and neither copied neighbour content into the frame.

## Decision

**Drop neighbour conditioning (do not adopt).** It falls far short of the pass criterion. It also adds an input to every call, and the gain is smaller than what the free tone match and the minimum-cost seam (#116) already achieve. Most of the remaining 30 is per-pixel detail (each crown and road edge drawn a little differently), which no conditioning removes. The stitcher hides it by cutting along a low-cost path and feathering 14 px.

The code stays as an opt-in prompt flag (`"neighbour_context": true`): it is a few lines and is unit-tested, and `tile-v10-inland-nb` is the `prompt_version` the ledger records for these two test tiles. No production prompt uses it.

**Stitch tuning:** none needed for this question. The stitch parameters (tone match fall-off, 14 px feather) stay as in ADR-003. Visible seams that remain on the live map are content mismatches between cells, such as a coastline drawn differently in two cells, as at Centro beach on #149. They are fixed by re-rolling the cell, not by the stitch.
