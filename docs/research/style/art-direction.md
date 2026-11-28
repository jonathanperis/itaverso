# Art direction: Itaverso style reference tile (#15)

This page sets the look of the Itaverso map and fixes the one *style reference tile* that every generation is conditioned on (epic #14).
The model comparison behind these choices is in [`../model-bakeoff.md`](../model-bakeoff.md) (#16).

![Style reference tile](reference-tile.png)

**[`reference-tile.png`](reference-tile.png)**: Praia dos Sonhos and the Cama de Anchieta rocks, 200 m across, 1024 × 1024 px.

| | |
|---|---|
| Base | Google Photorealistic 3D Tiles, rendered in a GitHub Actions job and deleted there (ADR-001). Orthographic view, heading 330°, pitch −45°, 200 m frame. The base render is **not** stored. |
| Model | xAI `grok-imagine-image-2.0`, `POST /v1/images/edits`, `resolution: "1k"`, no seed (the API has none) |
| Prompt | Variant `A-storybook`, quoted in full [below](#prompt-that-made-the-reference-tile) |
| Run | [46090264340](https://github.com/jonathanperis/itaverso/actions/runs/46090264340) (bake-off round 1), file `02-praia-dos-sonhos__A-storybook.jpg`, converted to PNG with no other change |
| SHA-256 | `643272c2364ca585116d3ef0fa056fa747c4ea77d8c97b2380f272e4bdf516b6` |
| Attribution | 3D base data: Google. Image model: xAI Grok Imagine. |

**Why this tile.** Of the 18 stylized tiles in the bake-off, it fits the brief best:
- It shows most of what Itanhaém is made of in one frame: sea and surf, beach, rocks, Atlantic Forest on the headland, low-rise roofs, streets, cars and beach umbrellas.
- It stays faithful to the base. Every building, the rocky point and the beach tracks are where the render had them.
- It replaced the harsh photo shadows with soft ones.
- In round 2 we fed it to the model as a second input image, and the four new areas came back in a consistent style (see the bake-off).

**What it lacks.** It has no colonial church or dense row of houses. The Centro tiles from round 2 (`01-centro-matriz__R-reference`) show how the same style handles those. If the owner wants a reference with a landmark, the next candidate is a Centro tile drawn *with* this reference, which would keep the style unchanged.

## Look and mood

A cheerful, sunny, hand-drawn isometric town: something you'd want to zoom around. It is in the spirit of [Small SF](https://smallsf.com), but it is not a copy of its art. We don't use Small SF images as model input, and the prompts don't name it.

| Topic | Decision |
|---|---|
| **View** | Same as the base: orthographic, 45° tilt, heading 330°, so the sea is at the bottom of the frame (#4). The model must keep the framing and scale exactly. |
| **Time of day** | Bright late morning, sun from the upper left. One fixed time for every tile, so neighbours match. No night or sunset variants for now. |
| **Line weight** | Clean dark-brown ink outlines (not black) of even, medium weight, about 1–2 px at 1024 px per 200 m. Crisp roof edges. Thin enough that small things such as cars, pools, umbrellas and fences stay readable. |
| **Fill and shading** | Flat colour fills with gentle cel shading, with no photo texture. Water gets simple white foam lines. |
| **Baked shadows** | The photogrammetry has hard, dark shadows baked in (#2). The prompt replaces them with **short, soft, light-blue shadows**. They stay in the same direction as the baked ones, which reads as "sun from the upper left" at heading 330°. We tried removing shadows completely (`C-flat-noshadow`): the scene looked flat and generic, so we keep soft shadows. |
| **Invented content** | Not allowed. The model must not add coast, beach, boats or umbrellas that the base doesn't show. Round 1 showed why: with "beach town" in the prompt, the Centro tile grew a beach that isn't there. The prompt now forbids this. |
| **Text and logos** | None in the tiles. Labels belong to the viewer (#25), and attribution belongs to the About page (#71). |

### Palette

The swatches below were sampled from the reference tile and the round-2 tiles, then rounded. They describe the look; they are not hard constraints on the model.

| Element | Colour | Hex (approx.) |
|---|---|---|
| Deep sea | teal | `#249391` |
| Shallow water and surf | light teal, with white foam lines | `#53a697` / `#f6f1e4` |
| Dry sand | warm golden | `#fad48d` |
| Wet sand and beach tracks | darker gold | `#e0b56f` |
| Atlantic Forest, dense canopy | deep green | `#334b34` |
| Lawns, praça grass and restinga | fresh green | `#7c9a4e` |
| Roofs | terracotta and coral clay | `#c8693d` – `#e08550` |
| Walls | whitewash and pastels (cream, mint, butter yellow, sky blue) | `#f3e6c8` and similar |
| Streets | warm grey | `#a8a29a` |
| Rocks (Cama de Anchieta, Boca da Barra) | warm brown-grey | `#76654e` |
| Shadows | soft blue-grey, short | — |
| Outlines | dark brown | `#3a2a20` |

**Open point for the owner: the river.** The base shows the Rio Itanhaém as near-black water, and the model paints it the same turquoise as the sea. A slightly greener, darker river would help it read on the map. This is not tested yet.

## Prompt that made the reference tile

Variant `A-storybook` in [`tools/style-bakeoff/run-round1.json`](../../../tools/style-bakeoff/run-round1.json), sent with the base render as `image`:

> Redraw this 45-degree aerial view of a small Brazilian beach town as a cheerful hand-drawn isometric city illustration. Keep every building, street, tree, beach and shoreline exactly where it is, with the same shape and size; do not add, remove or move anything, and keep the same framing. Style: clean dark-brown ink outlines of even medium weight, flat colour fills with gentle cel shading, crisp roof edges, readable small details (fences, pools, cars, boats, beach umbrellas). Lighting: bright sunny late morning, light from the upper left; replace the harsh dark photo shadows with short, soft, light-blue shadows. Palette: terracotta and coral clay roofs, whitewashed and pastel walls (cream, mint, butter yellow, sky blue), lush Atlantic Forest greens, warm golden sand, turquoise-to-teal sea with white foam lines, warm grey streets. No text, no labels, no logos, no frame or border.

## Prompt for every other tile

Variant `R-reference` in [`tools/style-bakeoff/run.json`](../../../tools/style-bakeoff/run.json). It is sent with `images: [<base render>, <reference-tile.png>]`. It has the same style words as above, plus a fix that stops invented coastline:

> &lt;IMAGE_0&gt; is a 45-degree aerial photo of part of a small Brazilian coastal town. &lt;IMAGE_1&gt; is the style reference. Redraw &lt;IMAGE_0&gt; as a cheerful hand-drawn isometric city illustration in exactly the art style, line weight, palette and lighting of &lt;IMAGE_1&gt;. Use only the layout of &lt;IMAGE_0&gt;; copy nothing from the content of &lt;IMAGE_1&gt;. Keep the exact framing and scale: every building, street, tree and shoreline stays where it is, with the same shape and size; do not zoom out, and do not add, remove or move anything. Only draw sea, sand, beach umbrellas or boats where they already appear in &lt;IMAGE_0&gt;; if &lt;IMAGE_0&gt; shows no water, draw none. Style: clean dark-brown ink outlines of even medium weight, flat colour fills with gentle cel shading, crisp roof edges, readable small details (fences, pools, cars, boats, beach umbrellas where present). Lighting: bright sunny late morning, light from the upper left; replace the harsh dark photo shadows with short, soft, light-blue shadows. Palette: terracotta and coral clay roofs, whitewashed and pastel walls (cream, mint, butter yellow, sky blue), lush Atlantic Forest greens, warm golden sand, turquoise-to-teal sea with white foam lines, warm grey streets. No text, no labels, no logos, no frame or border.

A prompt-only version, `A2-storybook` (the same text without the reference image), gave nearly the same result. The reference image adds palette consistency for about $0.01 more per tile; see the bake-off.

## How the reference was made, and the rules it follows

- **Workflow:** [`.github/workflows/style-bakeoff.yml`](../../../.github/workflows/style-bakeoff.yml), with code in [`tools/style-bakeoff/`](../../../tools/style-bakeoff/). It runs by manual dispatch only.
- **Renderer:** the existing renderer from #2 ([`tools/3d-tiles-coverage/render.mjs`](../../../tools/3d-tiles-coverage/render.mjs)), with a 1024 px frame.
- **Credit bar:** Cesium's credit bar (Google logo and "Google" data credit) is drawn on the page, 64 px below the square that is saved. That keeps the logo out of the model input. ⚠ Whether that crop is fine under Google's attribution rules for a transient, never-published internal render is **not verified**. The published tiles credit Google on the About page (ADR-001 guardrail 3).
- **Raw renders:**
  - They exist only in the job. They were uploaded once to a separate artifact kept for 1 day, which we deleted by hand after a private side-by-side check.
  - They were never committed or posted. The local copies used for the check were deleted right after.
- **What is committed:** only stylized output.
- **Terms of the tools used:** see [the bake-off's terms section](../model-bakeoff.md#xai-image-api-what-we-checked-step-0).

## Cost of #15

The reference tile came from bake-off round 1, so its cost is part of that run. The full cost table is in the bake-off.

| Run | Google tile requests | xAI images | xAI actual | Estimate, best / worst |
|---|---|---|---|---|
| Round 1 ([46090264340](https://github.com/jonathanperis/itaverso/actions/runs/46090264340)) | 644 | 9 | $0.554 | $0.55 / $3.90 |
