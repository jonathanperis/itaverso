# ADR-003: Image model and generation strategy

- **Status:** Accepted, 2026-11-28. The owner gave the go to generate all images incrementally with xAI. The owner's decisions on retention, the reference and hosting are recorded below.
- **Issue:** #18 (epic #14)
- **Evidence:**
  - model bake-off #16 ([`model-bakeoff.md`](../research/model-bakeoff.md), PR #95);
  - art direction and reference tile #15 ([`art-direction.md`](../research/style/art-direction.md), PR #94);
  - tile grid #4 ([`grid.md`](../grid.md), PR #96);
  - cost model #17 ([`cost-model.md`](../research/cost-model.md), PR #101);
  - ADR-001 (base imagery).

## Context

Every cell of the grid (#4) is rendered from Google Photorealistic 3D Tiles (ADR-001) and redrawn by an image model in the Itaverso style. #18 asked whether to use one model or a hybrid, for example GPT Image for references and landmarks and Flux + LoRA for the bulk.

What we know:

- **Only one model could be tried.** The project has keys for xAI and Google only (#80). GPT Image, Higgsfield and Flux + LoRA were not run.
- **xAI `grok-imagine-image-2.0` on `/v1/images/edits`** kept the geometry of all four test areas and drew them in one consistent style.
  - The prompt has to forbid invented content.
  - The style reference tile goes in as a second input.
  - Each call costs $0.08 at 1k with the reference and takes 20–28 s.
- **There is no seed.** Two identical requests differed by 22/255 (mean absolute difference per channel). Two overlapping tiles differed by about 30/255 in the overlap, against 3/255 for the base renders. The geometry lines up; tone and some roof colours do not.
- **Neighbour conditioning was tested and dropped (#126, 2026-12-02).** Sending the drawn neighbours as an extra input cut the overlap difference by only about 11 % (criterion: from about 30 to under 15); see section 4.
- **Cost (#17):** the xAI part of the whole city is about $105 at the baseline. The Google part is $0 or $1,505–3,156, depending on an unresolved billing question.

## Decision

### 1. Model: one model, xAI `grok-imagine-image-2.0`

| Setting | Value |
|---|---|
| Endpoint | `POST https://api.x.ai/v1/images/edits` |
| Model | `grok-imagine-image-2.0` (not the cheaper `grok-imagine-image`, which looked like a filtered photo and painted wet sand as sea) |
| Inputs | `images: [<base render>, <style reference tile>]`, both sent as base64 data URIs. No neighbour inputs: the seam test failed (#126). |
| Prompt | the `R-reference` prompt from #15/#16, versioned as `tile-v1` (see Prompt management) |
| Output | `resolution: "1k"`, `n: 1`, `response_format: "b64_json"` |
| Seed | none (the API has no seed) |

- **Single model, not hybrid, for now.** There is no other key to compare with. Every hybrid adds a second style to match across seams.
- **Hybrid stays open.** The idea of a stronger model for landmarks such as the Matriz or the Convento comes back when the bake-off is re-run (section 7).

### 2. Resolution and frame

- **Grid:** the #4 grid, unchanged: 0.25 m/px, a 1024 px frame, an 896 px core and a 128 px overlap. That gives 969 cells for the city and 94 for Phase 2.
- **Output: 1k.**
  - 2k on the same frame costs 25 % more. It draws more pixels than the 3D Tiles mesh has detail (#4).
  - A 2k frame covering 512 m (Small SF's tile size) would cut xAI calls by 64 %. But it is untested whether the model keeps small details over a frame 2.5× wider than in the bake-off, and it barely changes the Google cost (#17). Re-test it in the next bake-off; don't adopt it blind.
- **Base level of detail:** render at the 2 m level (Cesium `maximumScreenSpaceError` 8 at 0.25 m/px, #4).
  - The 4 m level halves the Google requests (#17). Round 2 of the bake-off showed no visible loss on one frame.
  - **If the Google billing check shows per-tile billing,** A/B the first Phase 2 batch at both levels. Switch to 4 m for the rest if the stylized tiles look the same.

### 3. Generation strategy and tile order

- **Seed and growth.**
  - The seed is cell (0, 0), the Igreja Matriz (#4).
  - Cells grow outward in batches of 15 (#34), as Small SF does, so each new cell has drawn neighbours next to it.
  - Phase 2 draws #46 (Centro, which includes the Boca da Barra cell (−2, 1)) before #47.
- **Deterministic order.** The tile order is a pure function of the grid, not of timing, so a re-run or a resumed job draws the same cells in the same order:
  1. Take the covered cells of the current phase area. Walk outward from the seed (or from the nearest drawn cell) with a breadth-first search over the 4-neighbours.
  2. Sort by the key `(bfs_distance, |j|, i)`: rings outward, then rows closer to the seed row, then west to east.
  3. Batch `n` holds positions `15n … 15n+14` of that list.
  4. Inside a batch, calls run in parallel (about 4 in flight). A cell may only use neighbours finished in **earlier** batches, so the order within a batch cannot change the result.
  5. #34 stores the order, a hash of the cell list, in its SQLite state.
- **Warm render sessions.** One browser session renders the 15 frames of a batch, honouring HTTP caching. #17 estimates this halves the Google requests per frame (238 vs 452). The transient renders still never leave the job.

### 4. Seam plan

**Always on: Small SF-style seam stitching (#35).** This is the baseline, because geometry already lines up across overlaps and only tone differs.

1. **Tone match in the overlap.** Before cutting, shift the new tile's colours toward the drawn neighbours. Use a per-channel mean/variance match, computed on the 128 px overlap and applied with a smooth fall-off toward the tile centre. This is classical image processing, free, and runs on stylized pixels only.
2. **Minimum-cost seam path** through the overlap, avoiding roofs and cars (#35).
3. **Feather 14 px** on each side of the path.

**Candidate: neighbour conditioning.** Send up to 3 drawn neighbour frames as `<IMAGE_2..4>`, with a prompt line asking the model to continue their tone at the shared edges.
- **Cost:** it adds about $0.02–0.06 per call (+25–75 % on xAI, #17).
- **Adopt it only if a test shows a clear gain.** The test runs 2 seam pairs, each drawn once with and once without neighbours, for 8 xAI images (about $1) and ≤ 300 Google requests.
- **Pass criteria:**
  - The mean absolute difference in the overlap drops from about 30 to **under 15**.
  - The stitched seam is not visible at 100 % in a blind check.
  - Geometry scores do not get worse.
  - The model does not copy content from a neighbour into the new frame.
- **Tested 2026-12-02 (#126): dropped.** With the neighbours' edge strips as one composite input (`tile-v10-inland-nb`), the overlap difference fell only from 33.2 to 29.8 and from 30.2 to 26.8 on two cells, far from the < 15 criterion, and tone after matching was no better. The stitcher keeps its tone match, minimum-cost seam and feather, and since #212 also evens the green tone between neighbouring cells. See `docs/research/seams/neighbour-conditioning.md`.
- **A cheaper variant to try in the same test:** send the neighbours' edge strips pasted into one composite image. That is 1 extra input instead of up to 3.

### 5. Retries, QA and re-rolls (#38)

**In the job (automatic).** While the base render still exists in the job, the job runner (#34) scores each output, then deletes the render. Only the scores are stored, never the render.

| Check | What it measures | Fail if (initial thresholds, tune in Phase 2) |
|---|---|---|
| Geometry | correlation of edge maps, base vs output | below the Phase 2 median − 2σ (no fixed value until measured) |
| Invented water | share of sea-coloured pixels where the base has no water | > 2 % of the frame |
| Framing | best alignment offset, base vs output | > 8 px, or any scale change |
| Seam | mean absolute difference in the overlap with drawn neighbours | > 40 / 255, after tone match |
| API | HTTP error, moderation refusal, wrong size | any |

- **On failure:** retry in the same job, reusing the render, up to **2 extra attempts**. The best-scoring candidate is kept. If all three fail, the cell is flagged for manual QA.
- **Ledger:** every attempt is logged (cell, attempt, reason code, scores, prompt version, cost) in the #34 cost ledger.

**Manual QA (#38).**
- **What the reviewer sees:** stylized tiles, their stitched neighbours and an OpenStreetMap overlay (open data). Raw renders are **not** part of the QA view. If a base comparison is really needed, it goes through a private Actions artifact kept for 1 day (ADR-001).
- **Re-rolls run in a later job,** so they must render the base again, which costs Google requests (#17 counts 50–100 % of retries this way).
- **Re-roll policy:**
  - at most **3 manual re-rolls** per cell per phase;
  - re-rolls are batched, so no run exceeds the ~$5 cap;
  - every candidate is kept as stylized output in a versioned path until the reviewer picks one;
  - a cell that still fails gets a note in the coverage tracker (#37) instead of more spending.
- **Feedback into #17:** the measured retry rate from Phase 2 replaces the assumed 35 %.

### 6. Prompt and reference management

- **Location:** prompts live in the repo as versioned files under `pipeline/prompts/`.
  - Example: `tile-v1.json` holds `id`, `version`, `model`, `resolution`, the prompt text, and the reference tile path and SHA-256.
  - #34 creates the directory when it lands. The current text is the `R-reference` prompt in `tools/style-bakeoff/run.json`.
- **The reference tile** is the Praia dos Sonhos tile from #15, kept by owner decision (2026-11-27). It stays at `docs/research/style/reference-tile.png`, SHA-256 `643272c2…16b6`. A new reference is a new file with a new hash, and the old one is never overwritten.
- **Versions are immutable.**
  - A change is a new file (`tile-v2.json`), committed in a PR that shows before/after on the fixed bake-off views.
  - Within a phase, the prompt changes only for a documented fix. Otherwise new and old tiles drift apart in style.
- **Every generated tile records** the prompt id and version, the reference hash, the model id, the xAI request id, its cost and a timestamp. These go in the #34 ledger and in the tile's metadata next to the stylized output. Any tile can then be traced to exactly what made it.
- **Prompt rules from #16, kept in every version:**
  - never call the place a "beach town";
  - forbid added water, sand and boats;
  - forbid zooming out;
  - ask for soft, short shadows rather than none;
  - no text, labels or logos.

### 7. When to re-run the bake-off

Re-run #16, with the same views, prompts, reference and scoring, when any of these happens:

- **A new key arrives** (OpenAI GPT Image, Replicate Flux / Flux + LoRA, Higgsfield, #80). This is also when single vs hybrid is reconsidered.
- **xAI releases a new image model version,** or changes the price per call by more than 25 %.
- **Phase 2 shows a problem:**
  - a measured retry rate above 50 %;
  - seams that the tone match and stitching cannot hide;
  - neighbour conditioning failing its test.
- **The 2k / 512 m frame option** needs its own test before it can be adopted (section 2).

The re-run needs the lead's OK to raise the bake-off's paid-run cap and request budget. It stays manual-dispatch only, with hard caps.

### 8. Data retention at xAI: default 30 days for now (owner decision, revised 2026-11-28)

- **Default at xAI:** it keeps "all API requests and responses … for 30 days" for abuse auditing. The FAQ says it does not train on API data without permission. Our requests contain renders of Google content.
- **Decision:** the owner turns **zero data retention (ZDR) on** for the xAI team in console.x.ai. It is a self-serve team setting that requires accepting xAI's Enterprise Terms. With ZDR, outputs must come back as base64 (`b64_json`) or go to our own pre-signed URLs; we already use base64.
- **Not yet confirmed; not a blocker.** On 2026-11-28 the owner explicitly approved generating now, before the toggle is confirmed. Until it is:
  - Each run logs `zdr_confirmed: false`.
  - The `XAI_ZDR_CONFIRMED` repository variable records the toggle once the owner flips it. It no longer gates runs.
- **Revised 2026-11-28: ZDR is not available for the key we use, so retention stays at xAI's default (30 days) for now. Revisit later.**
  - The pipeline's key belongs to the owner's Grok subscription dashboard, and the subscription covers its usage. That dashboard's privacy setting "does not cover Grok API usage"; API privacy there goes through xAI sales.
  - Self-serve ZDR (an Enable toggle that requires accepting xAI's Enterprise Terms) exists only on a separate console team. A key there would be billed to that team's prepaid credits, not to the subscription.
  - The owner chose to keep the subscription key and the default retention, and to revisit later.
  - What xAI keeps for 30 days is our request (a transient render of Google 3D scenery plus the style reference) and the stylized output. There is no personal data. xAI says it does not train on API data without permission.
  - Runs keep logging `zdr_confirmed: false`, so the record stays honest.
  - **Revisit when:** the project gets a business or enterprise xAI arrangement, the subscription gains API privacy controls, or ADR-001's guardrails are reviewed.
- **Why:** no third party keeps Google-derived inputs for 30 days, which is closer to the spirit of ADR-001 guardrail 1.
- ⚠ xAI says ZDR is "not recommended for most customers"; the reason was not checked. If ZDR turns out to block a feature we need, this section is revisited before falling back to the 30-day default.

### 9. Raw renders (ADR-001 guardrails, applied to generation)

- **Where they live:** renders exist only in the job's temp directory. They are deleted in an always-run cleanup step, even when the job fails.
- **Never uploaded:** they are never put in an artifact, a cache or R2. The debug exception is a private artifact kept for 1 day.
- **How they reach xAI:** as **base64 data URIs** in the request body, never as a hosted URL. We never ask xAI to host outputs (`b64_json`, not `url`).
- **What may be stored:** QA scores, numbers derived in-job, but never pixels of the render.
- **The credit bar** stays outside the saved square, as in the bake-off.
  - ⚠ Whether that crop is fine for a transient internal render is not verified (#15).
  - Published tiles credit "3D base data: Google" and "Image model: xAI Grok Imagine" on the About page (#71).

## Consequences

- **#33 (base render):**
  - Render with the #4 camera at 1024 px and SSE 8 (2 m level), with the 4 m level as a switch.
  - Render a batch in one warm browser session.
  - Log Google requests per frame, which feeds #17.
  - Keep renders in the job only.
- **#34 (job runner):**
  - Deterministic BFS order and batches of 15.
  - Neighbours only from earlier batches.
  - xAI client with `images[]` (base, reference, optional neighbours) and base64 in and out.
  - In-job checks and up to 2 automatic retries.
  - Ledger in SQLite with prompt version, reference hash, request id and cost.
  - Hard caps per run.
  - Logs the ZDR status (`XAI_ZDR_CONFIRMED`) in every run (section 8).
  - Provides the neighbour-conditioning test.
- **#35 (seams):** tone match in the overlap, then minimum-cost seam path, then 14 px feather. Plus a QA view of seams. Neighbour conditioning, if adopted, comes on top of this, not instead of it.
- **#38 (QA and re-roll):**
  - QA view built from stylized tiles and OSM, not raw renders.
  - Re-roll queue with at most 3 manual re-rolls per cell per phase, each running in a new job that re-renders the base.
  - Candidates kept until chosen.
  - Measured retry rate reported back to #17.
- ~~**Precondition:** xAI zero data retention confirmed on (section 8) before the first production run.~~ Dropped on 2026-11-28; see section 8.
- **Hosting** (R2 #29 in Phase 2, server #30 in Phase 3) is deferred by the owner and is not part of this decision's cost.
- **Cost:** the xAI part of the city is about $105 at this decision ($131–183 with neighbour conditioning). Google stays the open risk (#17). No run bigger than Phase 2 before the billing question is settled.
- **Lock-in is low.** The base render, grid, prompts and QA do not depend on xAI. Swapping the model means a new client and a re-run of the bake-off.

## Owner decisions so far (2026-11-27)

- **xAI zero data retention:** wanted ON, but not available for the subscription key. Default 30-day retention for now, revisit later (section 8, revised 2026-11-28).
- **Style reference:** keep the Praia dos Sonhos reference tile from #15.
- **Hosting:** deferred. R2 (#29) moves to Phase 2, the server (#30) to Phase 3.

## Open questions for the owner

1. ~~Approve this ADR~~: accepted on 2026-11-28.
2. ~~Confirm that ZDR is on.~~ Not available for the subscription key. The owner kept the default retention and will revisit later (section 8).
3. **Google billing:** check the Cloud billing report for the #2 and bake-off days, and set a daily quota on the Map Tiles API (#17).
4. ~~xAI billing~~: the owner confirmed on 2026-11-28 that the subscription covers API calls.
5. **River colour** and the credit-bar crop, still open from #15.

## Amendment 2026-12-06: Optional Gemini Nano Banana 2.1 provider for redraws (#227)

- **Context:** After drawing all 2,332 cells with xAI `grok-imagine-image-2.0`, xAI hit its shared weekly limit, blocking the 52 remaining `#149` / `#217` QA/audit redraws. Meanwhile, the owner's Google AI Ultra plan includes **$100/month** in Google Cloud / Gemini API credits (`CREDIT_TYPE_MONTHLY`, separate Prepay billing account with auto-reload off).
- **Coherence check (`x0_y0` + `x0_y1` against live Grok neighbors):**
  - Alignment passed `checks.mjs` with `[0, 0]` px shift and `0.439–0.646` edge correlation.
  - Standard unconditioned Nano Banana 2.1 differs noticeably in turf brightness and clean-line vector styling (`MAD32 = 22.16` raw on `x0_y0`). Adding the **64 px live Grok neighbour border strips** (`neighbour_context: true`) brought urban edge difference down to **`MAD32 = 2.01` raw / `1.09` tone-matched** on `x0_y0`, while open sand/beach seams still require tighter prompt/colour matching (`MAD32 = 14.62 → 11.60` on `x0_y1`).
- **Decision:** Keep xAI `grok-imagine-image-2.0` as the map's primary baseline and add Google Gemini **`gemini-nano-banana-2.1`** (`POST /v1beta/models/gemini-nano-banana-2.1:generateContent`, `1K`, `1:1`) as an optional second provider gated strictly behind explicit `tile-gemini-*` prompt selection (`provider: "gemini"`).
  - `tile-gemini-*` runs use `GEMINI_API_KEY` independently of xAI weekly quota.
  - Every `tile-gemini-*` run preserves replaced Grok tiles in `<area>/history/`, leaves `deploy=false` by default until reviewed via `photo-audit.yml` and eye checks, and leaves `pipeline/stitch.mjs` unchanged so incremental stitching runs fast without altering `stitchCodeHash`.
  - Site and progress/report attributions list both **xAI Grok Imagine** and **Google Gemini** (`3D base data: Google. Image models: xAI Grok Imagine, Google Gemini.`).

## Amendment 2026-12-11: Nano Banana 3 (gemini-nano-banana-3) 2x2 engine and Batch pipeline (#259)

- **Context:** Nano Banana 3 (`gemini-nano-banana-3`) introduces `2K`/`4K` native image output, a dedicated `UPSCALE` mode (`2K`/`4K`/`8K`, zero thinking/text prompt tokens), hard binary PNG `BASE_IMAGE` + `MASK` pixel-locked editing (`<= 2K`), configurable `thinkingLevel` (`MINIMAL`/`MEDIUM`/`HIGH`), and 50%-off asynchronous Batch API support (`:batchGenerateContent` via Files API).
- **2×2 macro-tile day generation (`tile-gemini-v2-day-2x2`):**
  - `pipeline/gemini-nb3.mjs` frames each `2×2` block `(bi, bj)` as one `2048×2048` (`512 m`) camera via `macro2x2Camera(bi, bj)` and extracts its four overlapping `1024×1024` constituent cells at exact `(64, 64)`, `(960, 64)`, `(64, 960)`, `(960, 960)` coordinates (`128 px` internal cross overlap with `0.00` seam drift), reducing seam boundaries 4× vs per-cell `1024` draws.
  - Adjacent `2×2` blocks lock outer `[0..192)` border strips (`64 px` outer crop margin plus the full `128 px` seam overlap that survives `sliceMacro2x2`), using a `#000000`/`#FFFFFF` binary PNG mask + `compositeMask` post-pass restoring `#000000` pixels byte-identically to suppress SynthID LSB drift. Only finished stylized neighbour pixels are ever locked.
  - Prompts standardize the art-direction HEX palette and omit transient beach umbrellas and minor parked cars so dynamic viewer sprites render cleanly.
- **ADR-001 transient boundary & Batch separation:**
  - Daytime `2×2` redraws consume transient Google Photorealistic 3D Tiles renders (`pipeline/render.mjs` at `framePx = 2048`, `timeoutMs = 240000`, Chromium page recycle every 4 frames, raw outputs deleted in temp `WORK_DIR`), so they continue running strictly via synchronous `:generateContent` and never touch the Gemini Files API.
  - Downstream `no_render` transformations (`tile-gemini-v2-upscale-4k`, `tile-gemini-v2-upscale-base-2k`, `tile-gemini-v2-night-2x2`, `tile-gemini-v2-mask-patch`) read exclusively existing stylized outputs from `TILES_DIR/tiles/`, require `0` Google 3D Tile requests, and are safe for 50%-off Batch API execution (`chunkBatchRequests` clamped cleanly under Tier 1's `2,000,000` enqueued token cap).
  - Surgical `mask_patch` repairs record `kind: "mask_patch"` in `ledger.jsonl` so manual Grok re-roll quotas are preserved while archiving replaced tiles in `<area>/history/`.


