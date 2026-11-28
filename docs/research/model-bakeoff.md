# Image model bake-off (spike for #16)

**Bottom line.** xAI `grok-imagine-image-2.0` image editing works as the redraw step, with one condition: the prompt must forbid invented content.
- With the fixed prompt plus the [style reference tile](style/reference-tile.png) (#15), it kept the geometry of all four test areas and drew them in one consistent style.
- Cost: **$0.08 per 1k tile** with the reference, $0.07 without, $0.09 at 2k (2k with the reference not tested). Each call took **20–28 s**.
- **Seams are the open problem.** Two overlapping frames line up in geometry, but tone and some roof colours differ in the overlap.
  - The xAI images API has no seed, so even the same input gives a different picture each time.
  - We'll need Small SF's seam-path stitching or neighbour-conditioned generation (#14).
- The cheaper `grok-imagine-image` is not good enough: it looks like a filtered photo and misreads wet sand as sea.
- GPT Image, Higgsfield and Flux + LoRA were **not run: no API key**.

- **Runs:** two paid runs, [46090264340](https://github.com/jonathanperis/itaverso/actions/runs/46090264340) (round 1) and [46090761528](https://github.com/jonathanperis/itaverso/actions/runs/46090761528) (round 2).
- **Pipeline:** [`.github/workflows/style-bakeoff.yml`](../../.github/workflows/style-bakeoff.yml) and [`tools/style-bakeoff/`](../../tools/style-bakeoff/).
- **Logs:** the full JSON log of each run is committed: prompts, model, latency, requests and cost per call. See [`style/bakeoff/round1/bakeoff-log.json`](style/bakeoff/round1/bakeoff-log.json) and [`round2/bakeoff-log.json`](style/bakeoff/round2/bakeoff-log.json).
- **Images:** all images on this page are **stylized output only**, downscaled to 512 px. The Google base renders were deleted in the job (ADR-001).
  - The base renders were compared with the outputs privately, through a 1-day artifact that we deleted by hand right after. They are not shown here.

## Models

| Model | Status | Notes |
|---|---|---|
| xAI `grok-imagine-image-2.0` | **Run** (round 1 + 2) | `/v1/images/edits` |
| xAI `grok-imagine-image` | **Run** (round 1, 2 tiles) | Cheaper tier |
| OpenAI GPT Image (Small SF uses "GPT Image 2") | **Not run, no key** | |
| Higgsfield | **Not run, no key** | |
| Replicate (Flux Kontext / Flux + LoRA) | **Not run, no key** | |

## How it was run

- **One job per run.** Each run does the following:
  1. Render the base views from Google 3D Tiles with the #2 renderer (orthographic, heading 330°, pitch −45°, **200 m frame, 1024 px**). The credit bar is drawn 64 px below the saved square.
  2. Send each view to xAI `POST /v1/images/edits` with each prompt variant. Settings: `response_format: b64_json`, `resolution: 1k` unless noted, `n: 1`.
  3. Write only the stylized images and `bakeoff-log.json` to the `stylized` artifact.
  4. Delete the raw renders before the job ends.
- **Caps enforced in code** (the run stops before it would go over them):

  | Cap | Value |
  |---|---|
  | Google tile requests per run | 650 (`REQUEST_BUDGET`; the requests after that are aborted) |
  | Minimum budget to start a view | 120 requests left (`MIN_REMAINING_PER_AREA`) |
  | xAI images per run | 20 (clamped to at most 30 in code) |
  | Estimated $ per run | $5 (clamped in code) |
  | Paid runs for this task | 3; earlier `[paid]` runs are counted through the Actions API (2 used) |

  - The $ cap counts the Google worst case at $5.2 per 1k requests, plus xAI at a conservative $0.08 (or $0.04) per image.
  - It also counts the real xAI cost from `usage.cost_in_usd_ticks`.
- **Detail level.**
  - Round 1 used Cesium `maximumScreenSpaceError` 20, which cost ~320 requests per view. Only two views fitted in the budget, and the third was skipped by the per-view guard.
  - Round 2 used SSE 32 (minimum geometric error 4 m instead of 2 m), which cost ~100 requests per view.
  - The coarser base did not visibly hurt the stylized result at this scale. ⚠ It is a confound between the rounds.
- **Areas.** These come from issue #16:

  | Area | View id | Rounds |
  |---|---|---|
  | Dense Centro (Igreja Matriz) | `01-centro-matriz` | 1, 2 |
  | Beach + kiosks (Praia dos Sonhos, Cama de Anchieta) | `02-praia-dos-sonhos` | 1 |
  | River mouth (Boca da Barra) | `03-boca-da-barra` | 2 |
  | Residential grid + orla (Cibratel) | `04-cibratel` | 2 |
  | Forest edge | — | **not covered** |
  | Seam neighbour: Centro moved 140 m to screen-right, 30% overlap with Centro | `01b-centro-east` | 2 |

  The forest edge was not covered within the request budget. Praia and Boca da Barra both show some Atlantic Forest on the headlands.

### Prompt variants

The full text of every prompt is in [`run-round1.json`](../../tools/style-bakeoff/run-round1.json) and [`run.json`](../../tools/style-bakeoff/run.json). The two production prompts are also quoted in [art-direction.md](style/art-direction.md).

| Id | Round | Idea |
|---|---|---|
| `A-storybook` | 1 | Cheerful hand-drawn isometric illustration: dark-brown medium outlines, cel shading, late-morning light, soft light-blue shadows, Itanhaém palette. It calls the place "a small Brazilian **beach town**". |
| `A-storybook-2k` | 1 | The same prompt at `resolution: 2k` (Centro only) |
| `B-watercolor` | 1 | Watercolour and gouache with fine sepia pen lines; shadows not mentioned |
| `C-flat-noshadow` | 1 | Crisp flat vector "game map"; remove the baked shadows and relight at midday |
| `D-storybook-lite` | 1 | Prompt A on the cheaper `grok-imagine-image` (Centro and Praia only) |
| `A2-storybook` | 2 | Prompt A, fixed: "coastal town", "do not zoom out", and "only draw sea, sand, umbrellas or boats where they already appear" |
| `R-reference` | 2 | A2 plus the style reference tile as a second input (`images: [base, reference]`, using `<IMAGE_0>` and `<IMAGE_1>`) |
| `R-reference-repeat` | 2 | The same request as `R-reference` on `01b`, sent again to measure run-to-run variation |

## Outputs

### Round 1: four styles on two areas

| Variant | Centro / Matriz | Praia dos Sonhos |
|---|---|---|
| A-storybook | ![](style/bakeoff/round1/01-centro-matriz__A-storybook.jpg) | ![](style/bakeoff/round1/02-praia-dos-sonhos__A-storybook.jpg) |
| B-watercolor | ![](style/bakeoff/round1/01-centro-matriz__B-watercolor.jpg) | ![](style/bakeoff/round1/02-praia-dos-sonhos__B-watercolor.jpg) |
| C-flat-noshadow | ![](style/bakeoff/round1/01-centro-matriz__C-flat-noshadow.jpg) | ![](style/bakeoff/round1/02-praia-dos-sonhos__C-flat-noshadow.jpg) |
| D-storybook-lite (`grok-imagine-image`) | ![](style/bakeoff/round1/01-centro-matriz__D-storybook-lite.jpg) | ![](style/bakeoff/round1/02-praia-dos-sonhos__D-storybook-lite.jpg) |
| A-storybook at 2k (downscaled) | ![](style/bakeoff/round1/01-centro-matriz__A-storybook-2k.jpg) | — |

**What round 1 showed**
- **The prompt makes the model invent things.**
  - "Beach town" made `A` add a whole beach, sea and boats to the Centro tile. It also zoomed out to fit them in.
  - The Matriz is about 600 m from the sea, and the base frame has no water.
  - `B` and `C` added a strip of sea at the edge, and so did the 2k run.
- **Praia `A` was faithful and the best-looking tile.** It became the style reference (#15).
- **Baked shadows depend on the prompt.**
  - `B` keeps the dark photo shadows.
  - `C` removes them, but the result is flat and generic, and it drops cars and small details.
  - `A` turns them into soft, short shadows, which is the look we want.
- **The cheaper model is not good enough.** `D` is the most literal on Centro, but it looks like a posterized photo. On Praia it painted the dark wet sand as sea.

### Round 2: fixed prompt (A2) vs. fixed prompt + reference tile (R)

| Area | A2-storybook | R-reference |
|---|---|---|
| Centro / Matriz | ![](style/bakeoff/round2/01-centro-matriz__A2-storybook.jpg) | ![](style/bakeoff/round2/01-centro-matriz__R-reference.jpg) |
| Centro east (seam neighbour) | ![](style/bakeoff/round2/01b-centro-east__A2-storybook.jpg) | ![](style/bakeoff/round2/01b-centro-east__R-reference.jpg) |
| Boca da Barra | ![](style/bakeoff/round2/03-boca-da-barra__A2-storybook.jpg) | ![](style/bakeoff/round2/03-boca-da-barra__R-reference.jpg) |
| Cibratel | ![](style/bakeoff/round2/04-cibratel__A2-storybook.jpg) | ![](style/bakeoff/round2/04-cibratel__R-reference.jpg) |

Run-to-run variation: the same request sent twice, `01b-centro-east__R-reference` and `__R-reference-repeat`.

| First call | Second call |
|---|---|
| ![](style/bakeoff/round2/01b-centro-east__R-reference.jpg) | ![](style/bakeoff/round2/01b-centro-east__R-reference-repeat.jpg) |

**What round 2 showed**
- **The fix works.** With the fixed prompt, no tile gained coast that isn't there, and the framing and scale stayed the same as the base.
- **Small details survive.** Pools, solar panels, parked cars, the orla kiosk, sand paths through the dunes and lot walls were all kept.
- **Boca da Barra.**
  - The frame is mostly the river mouth. The near-black river water became the same turquoise as the sea.
  - `A2` drew the rocky point (Pedra) as a forested shore. `R` kept it as rocks, which is closer to the base.
- **A2 and R look alike.** R is a little more muted and closer to the reference palette. A2 is a little brighter.
- **Repeats are not identical.** Sending the same request twice changed several grey roofs to terracotta, and some tree shapes. There is no seed to pin the result.

### Seams (Centro + Centro east, 30% overlap)

We aligned the two frames on the base renders. The best offset was 715 px horizontally and 0 px vertically, where the overlap matches almost exactly.
Then we compared the stylized overlaps, reporting the mean absolute difference per RGB channel (0–255):

| Pair | Mean abs. difference in the overlap |
|---|---|
| Base renders (for reference) | 3.0 |
| A2 (Centro) vs A2 (Centro east) | 30.0 |
| R (Centro) vs R (Centro east) | 29.4 |
| R (Centro) vs R-repeat (Centro east) | 33.1 |
| R vs R-repeat, same input, full frame | 22.0 |

Hard cut in the middle of the overlap, with no blending:

| A2-storybook | R-reference |
|---|---|
| ![](style/bakeoff/round2/seam-stitch-A2-storybook.jpg) | ![](style/bakeoff/round2/seam-stitch-R-reference.jpg) |

- **Geometry.** Roads, blocks and the praça strip are continuous across the cut.
- **What breaks.** The differences are colour and tone (grass, roof colours), plus a few small objects drawn differently.
- **What this means.** A plain cut shows the seam. Small SF's method should hide most of it: a best-match seam path plus a 14 px feather (#14).
- **Still to test:** feeding already-drawn neighbours as extra input images. The edits endpoint accepts up to 5 images, so this is possible, but we haven't tried it.

## Scores

Scale 1–5, higher is better. Scores come from looking at each output next to its base render, privately. Speed and cost come from the logs.
**Geometry** means faithfulness to the base: nothing added, removed or moved, and the same framing.

| Variant | Model | Style fidelity | Geometry | Fine detail | Seam friendliness | Baked shadows | Latency (s) | $ / image (actual) |
|---|---|---|---|---|---|---|---|---|
| A-storybook | 2.0 | 5 | 2 (Praia 5, Centro 1: invented beach) | 4 | n/t | 4: soft, short | 18–26 | 0.07 |
| A-storybook-2k | 2.0 | 5 | 1 (Centro: invented beach) | 5 | n/t | 4 | 23 | 0.09 |
| B-watercolor | 2.0 | 3: painterly, photo feel remains | 4 (Centro: sea strip added) | 4 | n/t | 2: dark shadows kept | 17–20 | 0.07 |
| C-flat-noshadow | 2.0 | 2: generic vector | 3 (sea added, buildings simplified) | 2: cars dropped | n/t | 5: removed (but flat) | 15 | 0.07 |
| D-storybook-lite | `grok-imagine-image` | 2: posterized photo | 3 (Centro 5, Praia 2: wet sand became sea) | 4 | n/t | 1: kept | 7–8 | 0.022 |
| **A2-storybook** | 2.0 | 5 | 5 (Boca 4) | 4 | 3 (overlap Δ 30.0) | 4 | 20–22 | **0.07** |
| **R-reference** | 2.0 | 5, closest to the reference | 5 | 4 | 3 (overlap Δ 29.4) | 4 | 21–28 | **0.08** |

- **n/t** means not tested.
- **Boats:** no frame contained boats, so boats were not tested. Fences and walls around lots were kept in Cibratel and Centro.
- **Cost:** actual cost per call, from `usage.cost_in_usd_ticks` (1 USD = 10¹⁰ ticks).
  - 1k edit with one input image: $0.07.
  - 1k edit with two input images: $0.08.
  - 2k edit with one input image: $0.09.
  - The list price is $0.04 for 2.0 and $0.02 for the base model. So the input image costs about $0.03 for 2.0, and about $0.002 for the base model.

## xAI image API: what we checked (step 0)

Read on 2026-11-27. Marked ⚠ where we could not verify.

| Topic | Finding | Source |
|---|---|---|
| **Models** | `grok-imagine-image` and `grok-imagine-image-2.0`. Both appear in this key's model list ([`xai-smoke/models.txt`](xai-smoke/models.txt)). | [image generation guide](https://docs.x.ai/docs/guides/image-generation), [models.txt](xai-smoke/models.txt) |
| **Image-to-image / editing** | **Yes.** `POST /v1/images/edits` takes `image: {url}` (a public URL or a base64 data URI, JPEG/PNG/WebP) or `images: [...]` with up to 5 inputs. The prompt refers to them as `<IMAGE_0>`, `<IMAGE_1>`, and so on. There is no mask parameter. Both models accepted edits in our runs. | [REST reference](https://docs.x.ai/developers/rest-api-reference/inference/images), [multi-image editing](https://docs.x.ai/developers/model-capabilities/images/multi-image-editing) |
| **Resolution** | `resolution`: `1k`, `1.5k` or `2k`. `aspect_ratio` has a list of ratios or `auto`, and by default follows the first input image. We got 1024² at `1k` and 2048² at `2k`. ⚠ The maximum input size is not documented. | REST reference |
| **Seed** | None documented, so results are not reproducible. | REST reference |
| **Price** | List price per image: `grok-imagine-image` $0.02, `grok-imagine-image-2.0` $0.04. The guide says edits are also billed for the input image, but we found no published input price. Measured: see [Scores](#scores). Batch API: no discount for images. | [pricing](https://docs.x.ai/developers/pricing), [image generation guide](https://docs.x.ai/docs/guides/image-generation) |
| **Rate limits** | ⚠ Not verified for image models; the pricing page does not list them. We sent 9 sequential calls per run with no 429s. | — |
| **Data retention** | By default, "all API requests and responses are stored on our servers (encrypted at rest) for 30 days" for abuse auditing, then deleted. ⚠ Images are not named explicitly, but "all API requests" would cover them. Generated media can be hosted by xAI and returned as a URL or `file_id`. We asked for `b64_json`. | [security FAQ](https://docs.x.ai/developers/faq/security) |
| **Training use** | The FAQ says xAI "never trains on your API inputs or outputs without your explicit permission". | security FAQ |
| **Zero data retention** | Available as a self-serve team-admin toggle in Team Settings, which requires accepting the Enterprise Terms. With ZDR on, outputs must be returned as base64 or uploaded to your own pre-signed URLs. xAI says "for most customers, we do not recommend enabling ZDR". **Not enabled**, because it is an account setting for the owner to decide. | security FAQ |
| **Output ownership** | The enterprise terms assign the provider's rights in Output to the customer. Older versions also say not to present Output as human-made, and that output may not be unique. ⚠ Not verified verbatim: the current terms page returned HTTP 403 to our fetch. The current docs and terms name the provider "SpaceXSI" (SpaceX Super Intelligence LLC). | [enterprise terms](https://x.ai/legal/terms-of-service-enterprise) |
| **Input rights** | We send renders of Google content to a third party. This is the derivative use ADR-001 already accepts as a risk. ⚠ Whether sending renders to an AI provider is a separate issue under Google's terms is not verified. | [ADR-001](../adr/001-base-imagery.md) |

## Cost of this spike

| Run | Google tile requests (root) | xAI images (HTTP calls) | xAI actual | Google best / worst | Total best / worst | Actions minutes |
|---|---|---|---|---|---|---|
| Dry check, push ([46090166043](https://github.com/jonathanperis/itaverso/actions/runs/46090166043)) | 0 | 0 | $0 | $0 / $0 | $0 / $0 | ~1 |
| Round 1 ([46090264340](https://github.com/jonathanperis/itaverso/actions/runs/46090264340)) | 644 (1) | 9 (9) | $0.554 | $0 / $3.35 | $0.55 / $3.90 | ~4 |
| Round 2 ([46090761528](https://github.com/jonathanperis/itaverso/actions/runs/46090761528)) | 385 (1) | 9 (9) | $0.680 | $0 / $2.00 | $0.68 / $2.68 | ~6 |
| **Total** | **1,029** | **18** | **$1.234** | **$0 / $5.35** | **$1.23 / $6.59** | **~11** |

- **Google best case:** only root requests are billed, or the requests fall inside the free monthly 1,000.
- **Google worst case:** every tile request is billed at $5.2 per 1k (#2). This is still unsettled. Check the Cloud billing report.
- **The log's `totalWorstCaseUsd`** (3.989 and 2.722) is a bit higher, because it uses the pre-call xAI estimate instead of the actual cost.
- **Each run stayed under the $5 cap,** even in the worst case. The total across runs is $6.59 worst case.

## Recommendation (feeds #17 and #18)

1. **Use xAI `grok-imagine-image-2.0` `/images/edits` with the `R-reference` prompt and the reference tile.**
   - **Cost:** $0.08 per 1k tile. ⚠ At 2k with a reference image, we expect about $0.10, but that is not measured.
   - **#17 cost model:** use **$0.08–0.10 per tile**, plus a retry factor of **~1.3×**. The retries cover rejected tiles: invented content, odd roof colours. With no seed, each retry is a fresh draw.
   - **Latency:** about 25 s per tile, done one at a time. Throughput comes from running calls in parallel, within rate limits we haven't verified.
2. **Don't use** the cheaper `grok-imagine-image` for production tiles.
3. **Seams need their own step.** Generating each tile independently won't line up in tone. Before #18 is decided, test the following:
   - Small SF-style seam-path stitching with a 14 px feather.
   - Passing already-drawn neighbours as extra input images (`images[2..4]`), growing outward from a seed tile.
   - The same test at 2k, Small SF's tile size, with a 400 m frame. That frame takes about 3–4× the Google requests of our 200 m frame at the same level of detail.
4. **Prompt rules to keep:**
   - never describe the place as a "beach town";
   - forbid added water, sand and boats;
   - forbid zooming out;
   - ask for soft, short shadows rather than none.
5. **#18 should rerun this bake-off** with GPT Image and Flux (Kontext / LoRA) once keys exist. Use the same views, prompts and reference, so the numbers are comparable.
   - The workflow takes a run config, so adding a model mostly means adding a client.
   - The paid-run cap (`MAX_PAID_RUNS`) and the request budget would need the lead's OK to raise.

## Open questions for the owner

- **Retention:** enable xAI zero data retention? Without it, xAI keeps submitted renders (Google content) and outputs for 30 days.
- **Credit bar:** is it acceptable to crop Cesium's credit bar out of the transient model input? ⚠ Not verified against Google's attribution rules (see art-direction.md).
- **Google billing:** settle the Google per-tile billing question (#2). Over both runs, 1,029 requests is either ~$0 or ~$5.35 of free-trial credit.
