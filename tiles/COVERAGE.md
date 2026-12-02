# Itaverso tile coverage

Updated 2026-12-02T02:36:10.279Z. Stylized tiles only; raw base renders are never stored (ADR-001).

**1304 of 2332 cells drawn, 1028 to go** (30 flagged for manual QA).

| Area | Issue | Phase | Cells | Done | Flagged | To go |
|---|---|---|---|---|---|---|
| Centro (`centro`) | #46 | 2 | 37 | 37 | 0 | 0 |
| Praia dos Sonhos + Cama de Anchieta + Boca da Barra (`sonhos-boca`) | #47 | 2 | 57 | 56 | 1 | 0 |
| Cibratel, Jardim Suarão, Belas Artes (`inner-ring`) | #76 | 6 | 485 | 479 | 6 | 0 |
| Gaivota, Loty, Jardim Coronel and the south strip (`south-strip`) | #77 | 6 | 169 | 162 | 7 | 0 |
| River and Atlantic Forest edge (`river-forest`) | #78 | 6 | 237 | 231 | 6 | 0 |
| Rest of the map rectangle (`outer`) | #176 | 6 | 1347 | 309 | 10 | 1028 |

## Spend so far (all runs, one record each in runs/)

| Runs | xAI calls | xAI images | xAI $ (API cost field) | Google root requests | Google $ (est.) | Google tile requests ($0) |
|---|---|---|---|---|---|---|
| 110 | 1837 | 1833 | $141.66 | 154 | $6.422 | 771700 |

Google bills Photorealistic 3D Tiles per root request (one per session) at about $0.006; the renderer's tile requests are not billed (billing report, #2, #17).

## Phase 2 map

`#` done, `!` flagged, `.` to go. Columns are i (west to east), rows are j (inland to sea).

```
    -10 -9 -8 -7 -6 -5 -4 -3 -2 -1  0  1  2  3  4
 -5   #  #                                       
 -4   #  #  #  #  #                              
 -3   #  #  #  #  #  #  #                        
 -2   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
 -1   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
  0   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
  1   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
  2   #  #  #  #  !  #  #  #  #  #  #  #  #  #  #
  3   #  #  #        #  #                        
```

## Manual QA (#38)

50 accepted, 0 rejected, 30 flagged and not reviewed yet; 211 manual re-rolls so far (at most 3 per cell per phase).
Contact sheets per area, flagged and rejected cells first: `qa/README.md`.

## Stitched output and previews (stitch.mjs, #35)

- `stitched/<area>/<cell>.webp`: seam-resolved 896 px cores, the canonical output (format: docs/stitched-tiles.md on main)
- `stitched/index.json`: placement, sources, tone and seam numbers per cell
- `phase2-preview.jpg`, `<area>/preview.jpg`: stitched previews at 1 m/px; `stitched/phase2-seams.jpg`: the same with seam paths in red

Attribution: 3D base data: Google. Image model: xAI Grok Imagine.
