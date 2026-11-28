# ADR-001: Base imagery source

- **Status:** Accepted, 2026-11-27. The risk is explicitly accepted by the project owner.
- **Issue:** #5 (epic #1)
- **Evidence:** #2 ([3D Tiles coverage spike](../research/3d-tiles/README.md))

## Context

The pipeline renders a base view of each tile (color, depth and height), then an image model redraws it in the smallita style (#32, #18). We considered three sources for that base:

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

- **Key or project suspension:** Google could suspend the API key or the Small ITA Cloud project.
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
