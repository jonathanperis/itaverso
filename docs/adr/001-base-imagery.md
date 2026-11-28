# ADR-001: Base imagery source

- **Status:** Accepted, 2026-11-27
- **Issue:** #5 (epic #1)
- **Evidence:** #2 ([3D Tiles coverage spike](../research/3d-tiles/README.md)); #3 still to run

## Context

The pipeline renders a base view of each tile (color, depth and height), then an image model redraws it in the smallita style (#32, #18). We considered three possible sources for that base:

1. Google Photorealistic 3D Tiles
2. A fallback built from open data: building footprints extruded in Blender, textured with imagery
3. A hybrid of the two

The spike in #2 found that Google covers Itanhaém well: all five areas have real photogrammetry at the deepest level of detail. Google's terms are the problem, not the coverage. The [Map Tiles policies](https://developers.google.com/maps/documentation/tile/policies) say:

- *"Don't create content based on Google Maps Content. For example, don't trace or digitize features from satellite imagery, build 3D or terrain models…"* (Maps Platform Terms §3.2.3(c), as quoted on that page).
- *"You must not pre-fetch, index, store, or cache any Content except under the limited conditions stated in the terms."*
- The API is for map visualizations. Image analysis, machine interpretation and geodata extraction are excluded.

A stylized map redrawn from Google renders is content based on Google Maps Content, and generating it means storing that content. Both options that involve Google conflict with the terms.

## Decision

**smallita derives nothing from Google Maps content.** No Google pixels, meshes, tiles or screenshots may be:

- fed to an image model, as input, style reference, prompt image or training data;
- traced, digitized or measured;
- stored in this repo, in R2 or in long-lived artifacts.

**The base render comes from open data**, in Blender (#3):

| Layer | Candidates | License |
|---|---|---|
| Building footprints | OpenStreetMap; Google Open Buildings; Microsoft Global ML Building Footprints; prefeitura cadastre | ODbL; CC BY 4.0 or ODbL; ODbL; to verify |
| Heights | OSM `height`/`building:levels`; Open Buildings 2.5D; estimates | as above |
| Terrain | Copernicus DEM GLO-30 | free with attribution |
| Ground texture | Sentinel-2 (10 m, color reference only); OpenAerialMap; São Paulo state (IGC) orthophotos | **to verify in #3** |

Google Open Buildings is a separate, openly licensed dataset, not Maps Platform content, so the rule above does not apply to it.

We exclude Esri and Google satellite imagery as textures unless we get a written license that allows derivative works.

**What Google 3D Tiles may still be used for:**

- internal visual spot checks, like #2;
- a possible future live, attributed 3D view inside an approved renderer.

In both cases they are rendered at runtime, never stored and never used as an input. The coverage workflow runs by hand only, has a hard request cap, and keeps its artifacts for 1 day.

## Consequences

- **#3 is now the main path.** It must report footprint coverage for the urban strip per source, and render one 2048 px tile.
- **Accuracy depends on OSM.** Missing or wrong buildings are fixed upstream in OSM, which also benefits the city. That ties in with the local accuracy review (#48).
- **Attribution:** the About page (#71) must credit "© OpenStreetMap contributors" and every other dataset used.
  - The drawn tiles are an ODbL *Produced Work*, which needs attribution.
  - If we publish our own corrected footprint database, it must be shared under ODbL.
- **Cost:** the base layer no longer needs Google tile requests. Google spend drops to about zero, and only the smoke test (#83) uses the key.
- **Style:** the illustrated look must come from our own renders and art direction (#15), not from Google imagery.
