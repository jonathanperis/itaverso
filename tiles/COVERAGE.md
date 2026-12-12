# Itaverso tile coverage

Updated 2026-12-12T08:36:38.083Z. Stylized tiles only; raw base renders are never stored (ADR-001).

**2332 of 2332 cells drawn, 0 to go** (59 flagged for manual QA).

| Area | Issue | Phase | Cells | Done | Flagged | To go |
|---|---|---|---|---|---|---|
| Centro (`centro`) | #46 | 2 | 37 | 36 | 1 | 0 |
| Praia dos Sonhos + Cama de Anchieta + Boca da Barra (`sonhos-boca`) | #47 | 2 | 57 | 57 | 0 | 0 |
| Cibratel, Jardim Suarão, Belas Artes (`inner-ring`) | #76 | 6 | 485 | 483 | 2 | 0 |
| Gaivota, Loty, Jardim Coronel and the south strip (`south-strip`) | #77 | 6 | 169 | 159 | 10 | 0 |
| River and Atlantic Forest edge (`river-forest`) | #78 | 6 | 237 | 236 | 1 | 0 |
| Rest of the map rectangle (`outer`) | #176 | 6 | 1347 | 1302 | 45 | 0 |

## Spend so far (all runs, one record each in runs/)

| Runs | xAI calls | xAI images | xAI $ (API cost field) | Google root requests | Google $ (est.) | Google tile requests ($0) |
|---|---|---|---|---|---|---|
| 262 | 3377 | 3359 | $249.70 | 448 | $20.392 | 2483482 |

Gemini runs: 311 calls, 311 images (~$21.13 est. against Google AI credits).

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
  0   #  #  #  #  #  #  !  #  #  #  #  #  #  #  #
  1   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
  2   #  #  #  #  #  #  #  #  #  #  #  #  #  #  #
  3   #  #  #        #  #                        
```

## Manual QA (#38)

483 accepted, 2 rejected, 57 flagged and not reviewed yet; 598 manual re-rolls so far (at most 3 per cell per phase).
Contact sheets per area, flagged and rejected cells first: `qa/README.md`.

## Stitched output and previews (stitch.mjs, #35)

- `stitched/<area>/<cell>.webp`: seam-resolved 896 px cores, the canonical output (format: docs/stitched-tiles.md on main)
- `stitched/index.json`: placement, sources, tone and seam numbers per cell
- `phase2-preview.jpg`, `<area>/preview.jpg`: stitched previews at 1 m/px; `stitched/phase2-seams.jpg`: the same with seam paths in red

Attribution: 3D base data: Google. Image models: xAI Grok Imagine, Google Gemini.
