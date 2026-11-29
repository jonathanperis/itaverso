# Itaverso tiles (generated output)

This branch holds **stylized output only**, written by the `Generate tiles` workflow
(`.github/workflows/generate-tiles.yml`, code in `pipeline/` on `main`). It is kept off
`main` so `main` stays light.

| Path | What |
|---|---|
| `tiles/<area>/<cell_id>.webp` | One stylized 1024 x 1024 frame per grid cell (#4), tone-matched to its finished neighbours. Cell id `x<i>_y<j>`; the 896 px core is the centre of the frame. |
| `tiles/<area>/preview.jpg`, `tiles/phase2-preview.jpg` | Stitched previews at 1 m/px (cores + 14 px feather). |
| `tiles/coverage.json`, `tiles/COVERAGE.md` | Coverage tracker (#37): status per cell, counts, spend so far. |
| `tiles/ledger.jsonl` | Append-only. `kind: call`: one line per xAI request (cell, attempt, prompt version and SHA-256, reference SHA-256, model, request id, cost, latency, ZDR status); `kind: checks`: its scores; `kind: selected`: which candidate became the tile, with seam numbers. The first 4 lines (run 46095327112) predate the `kind` field and hold all three in one line. |
| `tiles/runs/<run_id>.json` | One record per run, rewritten as the run goes: cells, xAI calls and cost, Google tile requests (best and worst case). |

Raw Google base renders are never stored here or anywhere else (ADR-001).
Attribution: 3D base data: Google. Image model: xAI Grok Imagine.
