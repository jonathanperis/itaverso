# ADR-001: Base imagery source

- **Status:** Accepted, 2026-11-27. The risk is explicitly accepted by the project owner.
- **Issue:** #5 (epic #1)
- **Evidence:** #2 (3D Tiles coverage spike, archived in git history / #233)

## Context

The pipeline renders a base view of each tile (color, depth and height), then an image model redraws it in the Itaverso style (#32, #18). We considered three sources for that base:

1. Google Photorealistic 3D Tiles
2. Open data: building footprints extruded in Blender
3. A hybrid of the two

The spike in #2 found that Google covers Itanhaém well. All five areas have real photogrammetry at the deepest level of detail, which no open dataset matches.

## Decision

**The base render is Google Photorealistic 3D Tiles**, redrawn by the image model. This is the same approach as smallsf.com.

## Known conflict with Google's terms (risk accepted)

This use conflicts with the [Map Tiles policies](https://developers.google.com/maps/documentation/tile/policies) as written:

- §3.2.3(c): *"Don't create content based on Google Maps Content… build 3D or terrain models…"*. A stylized map redrawn from the renders is content based on them.
- *"You must not pre-fetch, index, store, or cache any Content…"*. Generating tiles means rendering and holding Google content at least for the length of a job.
- The API is for map visualizations. Machine interpretation and image analysis are excluded.

**Not exposing the original renders lowers how visible the use is, but it does not make it compliant.** The project owner reviewed this and chose to accept the risk. The realistic consequences are:

- **Key or project suspension:** Google could suspend the API key or the Itaverso Cloud project.
- **Takedown:** a takedown or copyright request could force us to pull the published tiles.
- **Lost access:** we could lose access to Google Maps Platform for this account.

This is not legal advice. Revisit the decision if Google gets in touch, or if the project becomes commercial.

## Guardrails

1. **Google renders are transient.** They are produced inside a pipeline job and deleted when the job ends.
   - They are never committed, never uploaded to R2 and never published.
   - Debug artifacts are kept for at most 1 day.
   - Only the stylized output is stored.
2. **No raw Google content is exposed.** That covers the viewer, the site, PRs, issues and social posts.
   - Comparison images (before/after) stay private.
3. **Honest attribution.** The About page (#71) credits "3D base data: Google" and lists every other source.
   - We don't hide where the base comes from.
4. **Cost caps.** Every Google job has a hard request cap and runs by manual dispatch only.
   - A whole-city run waits for the cost model (#17), which must account for city-scale tile requests.
   - Before scaling, the per-tile billing question from #2 must be settled from the Cloud billing report.
   - The free trial is never upgraded automatically.
5. **Plan B stays ready.** The open-data render (#3) is kept as a fallback, so a suspension or takedown doesn't end the project.
   - It uses OSM, Open Buildings and Microsoft footprints with Copernicus DEM in Blender.
   - Where it is good enough, it can replace Google in single areas.

## Consequences

- **Pipeline:** #33 (headless base render per tile) uses the CesiumJS + Google 3D Tiles setup from #2, with these guardrails built in.
- **Lighting:** shadows are baked into the photogrammetry (#2). The style prompt or a relighting pass has to deal with them.
- **#3 is plan B, not a blocker.** It can run after the main pipeline exists.

## Amendment (2026-11-29): Google imagery in audit jobs (#149)

**Decision.** The project owner approved, on 2026-11-29, using Google imagery **transiently inside audit jobs** to check the map against reality. Two sources are allowed:

1. **The same 3D render used for generation:** Photorealistic 3D Tiles, the grid camera and the same SSE, rendered again by the `Audit tiles against photos` workflow (`pipeline/photo-audit.mjs`).
2. **Google 2D satellite tiles** from the Map Tiles API: `https://tile.googleapis.com/v1/2dtiles/{z}/{x}/{y}`, with a session from `createSession` with `mapType: satellite`.

**Guardrails.** These extend the ones above.

- **Transient only.** Both kinds of imagery exist only inside the job.
  - A 3D render is written to the job's temp dir (`$RUNNER_TEMP/work`), read once and deleted as soon as its cell is scored.
  - Satellite tiles are held in memory only and never touch the disk.
  - An always-run step deletes the work dir.
- **Never kept or shown.** Neither is ever committed, uploaded, cached (no `actions/cache`, no artifact), logged or shown.
- **Only numbers are stored.** Per-cell scores, reasons and request counts go to `tiles/qa/photo-audit.json`, and a run record to `tiles/runs/`.
  - The report `tiles/qa/photo-audit.md` shows crops of **our stylized cores and OpenStreetMap only**.
  - The workflow's push step refuses any other file.
- **Caps.** Every Google request is counted, and the satellite tile requests are added to that count.
  - Each run has a hard cap on 3D tile requests and on 2D tile requests.
  - The cumulative Google budget (`GOOGLE_TASK_BUDGET_USD`, at most $325, `pipeline/budget.mjs`) counts audit runs as well as generation runs.
  - Audits use manual dispatch only and make no xAI calls.
- **Attribution stays as it is:** "3D base data: Google" on the About page. The audit adds no public content derived from Google imagery.

This is the same accepted risk as above (§3.2.3(c), no caching, no image analysis): analysing the imagery is machine interpretation of Google content. The guardrails keep the use as small and invisible as the generation's.

## Amendment (2026-12-08): Derived depth maps for occlusion (#68)

**Decision.** The project owner confirmed Option 2 (2026-11-28, reconfirmed 2026-12-08): storing and publishing **derived depth/height rasters** rendered from Google Photorealistic 3D Tiles is permitted solely for moving-object occlusion in the viewer (#68).

**Guardrails.** These extend the ones above.

- **No RGB or colour imagery stored.** Zero RGB/colour imagery is committed, stored, cached, or exposed. Any raw colour render produced during a job stays strictly transient inside the job (`$RUNNER_TEMP`) and is deleted in an always-run step.
- **Storage & serving.** Derived source depth rasters live in the private source bucket (`R2_SOURCE_BUCKET`, `pipeline/sourcesync.mjs`) with metadata tracked on the `tiles` branch; quantized depth pyramid tiles built by `crates/tiler` are served content-addressed alongside colour tiles from public R2 (`tiles.jonathanperis.dev`).
- **Caps & dispatch.** Depth generation runs by manual `workflow_dispatch` only with hard request caps, cumulative `GOOGLE_TASK_BUDGET_USD` ($325, `pipeline/budget.mjs`) accounting across generation, audit, and depth runs, and $0 xAI calls.
- **Attribution & risk.** Honest attribution (`"3D base data: Google"` on the About page) stays unchanged. This carries the same accepted risk under §3.2.3(c) (no caching of Google imagery, no raw colour content exposed).
