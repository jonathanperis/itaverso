# Cost model for the full city (#17)

- **Issue:** #17 (epic #14)
- **Script:** [`tools/cost-model/cost_model.py`](../../tools/cost-model/cost_model.py) (Python 3 stdlib, no network, no keys) with every input in [`params.json`](../../tools/cost-model/params.json)
- **Inputs:** tile grid #4 ([PR #96](https://github.com/jonathanperis/itaverso/pull/96), `docs/grid.md`), style bake-off logs #15 ([PR #94](https://github.com/jonathanperis/itaverso/pull/94)), model bake-off #16 ([PR #95](https://github.com/jonathanperis/itaverso/pull/95), `docs/research/model-bakeoff.md`), Google pricing from #2 ([`3d-tiles/README.md`](3d-tiles/README.md)), ADR-001
- **Paid calls made for this issue:** none

## Bottom line

- **The image model is cheap; Google is the unknown.** At the chosen grid (969 cells at 0.25 m/px, 1k frames, the style reference as a second input), the xAI bill for the whole city is about **$105** (1,308 calls at $0.08, retries included). With neighbour conditioning it is **$131–183**.
- **Google decides whether this costs ~$100 or ~$1,500–3,200.**
  - If only root requests are billed (best case), Google is about **$0**.
  - If every tile request is billed (worst case), the city needs about **275k–600k** tile requests, which is **$1,505–3,156** at the published tiers. This is 5–10 times the free-trial credit.
  - Which one applies is still unresolved (#2). **It has to be settled from the Cloud billing report before any run bigger than Phase 2.**
- **Phase 2 alone (#46 + #47, 94 cells) costs $10 of xAI plus $0 or $154–344 of Google.** The worst case fits what is left of the trial credit (≈ $285) only if renders reuse a warm browser session. Rendering at the 4 m level of detail halves the Google part ($74–169) and fits either way.
- **Google cost follows ground area and level of detail, not the cell count.** Going to 0.35 or 0.5 m/px cuts xAI calls by 2–3.5×, but the same ground at the same detail needs the same tiles, so the Google worst case barely moves. Only a coarser level of detail (4 m instead of 2 m) or reusing a warm session cuts it.
- **GPU / LoRA: N/A.** There is no Replicate or other GPU key or plan (#80), so no training cost is modelled.

## What is counted

| Item | How it is counted | Source |
|---|---|---|
| Cells per phase area | `count_tiles.py --mpp` output, stored in `params.json` | #4, PR #96 |
| xAI calls | cells × (1 + 35 % retries) | retry rate assumed in #4 and #16 |
| $ per xAI call | 1k with the reference: $0.08; 2k: +$0.02; each neighbour input: +$0.01 (measured once) to +$0.03 (assumed) | `usage.cost_in_usd_ticks` in the #16 logs |
| Base renders | cells × (1 + 2 % render failures + 35 % retries × the share that needs a new render: 50–100 %) | assumption, see below |
| Google tile requests per render | fitted from the bake-off and #2 logs, scaled to the frame size, warm or cold session | see next section |
| Google $ | best case: $0. Worst case: every tile request at the published tiers, 1,000 free a month, each phase priced as its own month | [Google pricing](https://developers.google.com/maps/billing-and-pricing/pricing), read 2026-11-27 |
| GitHub Actions minutes | renders × render time + calls × 25 s ÷ 4 in flight + 2 min per job of 15 | #16 latencies, assumption |
| GPU / LoRA training | **N/A**: no key, no plan | #80 |
| Storage and hosting | **Not in the totals.** Deferred by the owner and not yet incurred; see [Hosting (later, not yet incurred)](#hosting-later-not-yet-incurred) | owner decision 2026-11-27 |

**Why retries matter for Google.** Raw renders are transient (ADR-001). A retry inside the same job can reuse the render it already has, so it costs only an xAI call. A re-roll after manual QA (#38) runs in a later job and must render the base again, so it costs Google requests too. The model assumes that between half and all retries need a new render.

## Google tile requests per frame

The bake-off logs record the Google requests for each base view (`google.renders[].googleRequests` in `bakeoff-log.json`). Two views were rendered at the same 2 m level of detail with two frame sizes: 400 m in #2 and 200 m in round 1. That splits the requests into a fixed part (the tree from the root down, paid by every cold view) and a part that grows with the frame area:

| View | 400 m frame (#2, SSE 16) | 200 m frame (round 1, SSE 20) | Fixed per cold view | Per m² of image plane |
|---|---|---|---|---|
| Centro / Matriz | 776 | 365 | 228 | 0.00343 |
| Praia dos Sonhos | 698 | 278 | 138 | 0.00350 |

- **Our frame** is 256 m at 1024 px, 0.25 m/px. #4 asks #33 to use `maximumScreenSpaceError` 8 there, which reaches the same 2 m level as the logged views.
- **Cold** means each frame is rendered in a fresh browser session: fixed part + frame area × density = **367–452 requests per frame**.
- **Warm** means one browser session renders a batch of 15 neighbouring frames and keeps its HTTP cache. That is allowed: the policies require clients to honour `max-age`. Each frame then fetches roughly its own 224 m core plus 30 % for batch edges, plus 1/15 of the fixed part: **about 238 requests per frame**. ⚠ This is an assumption. The only support is `01b-centro-east` in round 2, which needed just 28 requests right after its overlapping neighbour.
- **4 m level of detail** (SSE 32 at 0.195 m/px in round 2, or SSE 16 at 0.25 m/px) needed about half the requests for the same Centro frame (184 vs 365). Round 2 found that the coarser base did not visibly hurt the stylized tile at this scale, but that was one look at one frame.
- **0.5 m/px with SSE 8** automatically drops to the 4 m level, because the screen-space error is counted in pixels. Keeping the 2 m level there needs SSE 4.

## Results

All figures come from `python3 tools/cost-model/cost_model.py`, pasted unchanged below. Each range is low–high: low uses a warm session, half the retries re-rendering and the cheaper fit; high uses cold sessions, every retry re-rendering and the dearer fit. "Google best" is always $0.

```
Parameters: retry rate 35%, re-render share 50%–100%, render failures 2%; 2 neighbour inputs on average when conditioning.
```

### Requests and price per frame

| Fit from view | Fixed per cold view | Per m² of image plane |
|---|---|---|
| 01-centro-matriz | 228 | 0.00343 |
| 02-praia-dos-sonhos | 138 | 0.00350 |

| Scenario | Frame (m) | Core (m) | Requests per render (warm–cold) | $ per xAI call |
|---|---|---|---|---|
| Baseline: 0.25 m/px, 1k, reference, no neighbours, 2 m detail | 256 | 224 | 238–452 | $0.08 |
| 0.35 m/px | 358 | 314 | 453–668 | $0.08 |
| 0.5 m/px, 2 m detail (SSE 4) | 512 | 448 | 909–1,126 | $0.08 |
| 0.5 m/px, 4 m detail (SSE 8) | 512 | 448 | 454–563 | $0.08 |
| 2k wide: 0.25 m/px, 512 m frame | 512 | 448 | 909–1,126 | $0.10 |
| 2k detail: 256 m frame drawn at 2048 px | 256 | 224 | 238–452 | $0.10 |
| Baseline + neighbour conditioning | 256 | 224 | 238–452 | $0.10–$0.14 |
| Baseline at 4 m detail | 256 | 224 | 119–226 | $0.08 |
| 2k wide + neighbours | 512 | 448 | 909–1,126 | $0.12–$0.16 |
| Dearest: 2k detail + neighbours | 256 | 224 | 238–452 | $0.12–$0.16 |

### Baseline per phase area

| Area | Phase | Issue | Cells | xAI calls | Google requests | xAI $ | Google $ best | Google $ worst |
|---|---|---|---|---|---|---|---|---|
| Centro | 2 | #46 | 37 | 50 | 10,501–22,935 | $4.00 | $0 | $63–$138 |
| Praia dos Sonhos + Cama de Anchieta + Boca da Barra | 2 | #47 | 57 | 77 | 16,177–35,333 | $6.16 | $0 | $97–$212 |
| Cibratel, Jardim Suarão, Belas Artes | 6 | #76 | 484 | 653 | 137,366–300,018 | $52 | $0 | $824–$1,800 |
| Gaivota, Loty, Jardim Coronel and the south strip | 6 | #77 | 154 | 208 | 43,707–95,460 | $17 | $0 | $262–$573 |
| River and Atlantic Forest edge | 6 | #78 | 237 | 320 | 67,264–146,909 | $26 | $0 | $404–$881 |
| **Phase 2** | 2 | | **94** | **127** | **26,678–58,268** | **$10** | **$0** | **$154–$344** |
| **Phase 6** | 6 | | **875** | **1,181** | **248,337–542,387** | **$95** | **$0** | **$1,351–$2,812** |
| **Total** | | | **969** | **1,308** | **275,015–600,655** | **$105** | **$0** | **$1,505–$3,156** |

Per-area Google worst case uses the first paid tier ($6.00 per 1,000) with no free allowance; phase rows and the total price each phase as its own month with the free 1,000 and the tiers.

### Options, whole city

| Option | Cells | xAI calls | xAI $ | Google requests | Google $ worst | Total, Google best | Total, Google worst | Total worst if xAI is covered | Actions min |
|---|---|---|---|---|---|---|---|---|---|
| Baseline: 0.25 m/px, 1k, reference, no neighbours, 2 m detail | 969 | 1,308 | $105 | 275,015–600,655 | $1,505–$3,156 | $105 | $1,609–$3,260 | $1,505–$3,156 | 602–644 |
| 0.35 m/px | 510 | 688 | $55 | 276,130–466,692 | $1,510–$2,498 | $55 | $1,565–$2,553 | $1,510–$2,498 | 462–506 |
| 0.5 m/px, 2 m detail (SSE 4) | 278 | 375 | $30 | 301,924–428,789 | $1,644–$2,302 | $30 | $1,674–$2,332 | $1,644–$2,302 | 423–472 |
| 0.5 m/px, 4 m detail (SSE 8) | 278 | 375 | $30 | 150,962–214,394 | $861–$1,190 | $30 | $891–$1,220 | $861–$1,190 | 423–472 |
| 2k wide: 0.25 m/px, 512 m frame | 278 | 375 | $38 | 301,924–428,789 | $1,644–$2,302 | $38 | $1,682–$2,340 | $1,644–$2,302 | 423–472 |
| 2k detail: 256 m frame drawn at 2048 px | 969 | 1,308 | $131 | 275,015–600,655 | $1,505–$3,156 | $131 | $1,635–$3,286 | $1,505–$3,156 | 602–644 |
| Baseline + neighbour conditioning | 969 | 1,308 | $131–$183 | 275,015–600,655 | $1,505–$3,156 | $131–$183 | $1,635–$3,339 | $1,505–$3,156 | 602–644 |
| Baseline at 4 m detail | 969 | 1,308 | $105 | 137,508–300,328 | $791–$1,636 | $105 | $896–$1,741 | $791–$1,636 | 602–644 |
| 2k wide + neighbours | 278 | 375 | $45–$60 | 301,924–428,789 | $1,644–$2,302 | $45–$60 | $1,689–$2,362 | $1,644–$2,302 | 423–472 |
| Dearest: 2k detail + neighbours | 969 | 1,308 | $157–$209 | 275,015–600,655 | $1,505–$3,156 | $157–$209 | $1,662–$3,365 | $1,505–$3,156 | 602–644 |

### Options, Phase 2 only (#46 + #47)

| Option | Cells | xAI calls | xAI $ | Google requests | Google $ worst | Total, Google best | Total, Google worst | Actions min |
|---|---|---|---|---|---|---|---|---|
| Baseline: 0.25 m/px, 1k, reference, no neighbours, 2 m detail | 94 | 127 | $10 | 26,678–58,268 | $154–$344 | $10 | $164–$354 | 59–63 |
| 0.35 m/px | 48 | 65 | $5.18 | 25,989–43,924 | $150–$258 | $5.18 | $155–$263 | 45–49 |
| 0.5 m/px, 2 m detail (SSE 4) | 27 | 36 | $2.92 | 29,324–41,645 | $170–$244 | $2.92 | $173–$247 | 42–47 |
| 0.5 m/px, 4 m detail (SSE 8) | 27 | 36 | $2.92 | 14,662–20,822 | $82–$119 | $2.92 | $85–$122 | 42–47 |
| 2k wide: 0.25 m/px, 512 m frame | 27 | 36 | $3.65 | 29,324–41,645 | $170–$244 | $3.65 | $174–$248 | 42–47 |
| 2k detail: 256 m frame drawn at 2048 px | 94 | 127 | $13 | 26,678–58,268 | $154–$344 | $13 | $167–$356 | 59–63 |
| Baseline + neighbour conditioning | 94 | 127 | $13–$18 | 26,678–58,268 | $154–$344 | $13–$18 | $167–$361 | 59–63 |
| Baseline at 4 m detail | 94 | 127 | $10 | 13,339–29,134 | $74–$169 | $10 | $84–$179 | 59–63 |
| 2k wide + neighbours | 27 | 36 | $4.37–$5.83 | 29,324–41,645 | $170–$244 | $4.37–$5.83 | $174–$250 | 42–47 |
| Dearest: 2k detail + neighbours | 94 | 127 | $15–$20 | 26,678–58,268 | $154–$344 | $15–$20 | $169–$364 | 59–63 |

### Google free-trial fit (worst-case billing)

- Trial credit: R$ 1,830.55 ≈ US$ 330.
- Already used, worst case: 8,529 requests ≈ $45. Left: ≈ $285.

| Option | Phase 2 Google $ worst | Fits what is left? | Whole city Google $ worst | Fits? | Cells the credit left would buy (warm–cold) |
|---|---|---|---|---|---|
| Baseline: 0.25 m/px, 1k, reference, no neighbours, 2 m detail | $154–$344 | only warm | $1,505–$3,156 | no | 167–77 |
| 0.35 m/px | $150–$258 | yes | $1,510–$2,498 | no | 88–52 |
| 0.5 m/px, 2 m detail (SSE 4) | $170–$244 | yes | $1,644–$2,302 | no | 44–31 |
| 0.5 m/px, 4 m detail (SSE 8) | $82–$119 | yes | $861–$1,190 | no | 87–62 |
| 2k wide: 0.25 m/px, 512 m frame | $170–$244 | yes | $1,644–$2,302 | no | 44–31 |
| 2k detail: 256 m frame drawn at 2048 px | $154–$344 | only warm | $1,505–$3,156 | no | 167–77 |
| Baseline + neighbour conditioning | $154–$344 | only warm | $1,505–$3,156 | no | 167–77 |
| Baseline at 4 m detail | $74–$169 | yes | $791–$1,636 | no | 335–153 |
| 2k wide + neighbours | $170–$244 | yes | $1,644–$2,302 | no | 44–31 |
| Dearest: 2k detail + neighbours | $154–$344 | only warm | $1,505–$3,156 | no | 167–77 |



### Reading the options

| Lever | Effect on xAI | Effect on Google worst case | Comment |
|---|---|---|---|
| 0.25 → 0.35 m/px | −48 % | same low end, high end −21 % (fewer cold-view overheads) | loses detail: a car becomes 13 px |
| 0.25 → 0.5 m/px at 2 m detail | −71 % | low end +9 %, high end −27 % | a car becomes 9 px, below what the 3D Tiles carry (#4) |
| 2 m → 4 m level of detail | none | **−47 to −50 %** | the cheapest big lever; quality impact only judged on one frame |
| 1k → 2k, same 256 m frame | +25 % | none | more pixels than the 3D Tiles mesh has detail (#4) |
| 1k → 2k, 512 m frame at 0.25 m/px | −64 % | as 0.5 m/px at 2 m detail | Small SF's tile size; untested whether the model keeps detail across a frame 2.5× wider than in the bake-off |
| Neighbour conditioning (2 extra inputs on average) | +25 to +75 % | none | may lower the retry rate; untested |
| Warm vs cold sessions | none | about −50 % | an engineering choice in #33/#34, worth building in |
| Retry rate 35 % → 50 % | +11 % | +6 to +9 % | `--set retries.styleRetryRate=0.5`: total 1,454 calls, $116 xAI, $1,594–3,443 Google worst |

## Free-trial and xAI fit

**Google free trial.** The owner's Google Cloud trial credit is R$ 1.830,55, about US$ 330. It ends 90 days after activation and is never upgraded automatically.
- ⚠ The activation date was not checked here. If the trial ends before a run, that run cannot be paid from it, and nothing in this project may upgrade the account.
- **Already used, worst case:** #2 and the bake-off made 8,529 tile requests. If every request is billed, that is about $45 of the credit, leaving about **$285**.
- **Worst case, the trial covers:**
  - **Phase 2** at the baseline, only with warm sessions ($154–344).
  - **Phase 2** at the 4 m level or at 0.35 m/px ($74–169, $150–258), either way.
  - **Never the whole city**, whatever the option ($791–3,156).
- **Best case** (only root requests billed): the whole city uses a few hundred root requests, under the 1,000 free a month, so about $0 of credit.
- **A hard stop is safer than an alert.** Budget alerts in Google Cloud do not stop spending. A daily quota on the Map Tiles API (APIs & Services → Quotas) does. Setting one is an owner action in the console.

**xAI.**
- **Pay-as-you-go:** the whole city costs $105 at the baseline, and $157–209 for the dearest option. Phase 2 costs $10–20. The bake-off so far cost $1.23.
- **Covered by the owner's subscription:** the owner reports that their xAI subscription covers API usage (#17 comment, #80). In that case the marginal cost per tile is about $0 up to the subscription's limits, and the "Total worst if xAI is covered" column applies.
  - ⚠ **Not verified.** xAI's public docs describe API usage as prepaid console credits, separate from consumer subscriptions ([billing](https://docs.x.ai/console/billing)).
  - The bake-off calls returned a metered `cost_in_usd_ticks`. The owner can confirm on console.x.ai which balance those $1.23 came from.
  - We found no published monthly image allowance for subscriptions.
- **Rate limits are not a bottleneck.** The image models allow 6 requests per second at tier 0, rising with cumulative API spend since 2026-01-01 ([consumption and rate limits](https://docs.x.ai/docs/key-information/consumption-and-rate-limits), read 2026-11-27). No per-day image cap is listed. Each call takes 20–28 s, so even 4 calls in flight is far below the limit.

**GitHub Actions.**
- **Whole city:** about 600–650 runner minutes at the baseline, 420–510 at the coarser options.
- **Phase 2:** about 60 minutes.
- **Budget:** the private repo has 3,000 minutes a month, shared with all other jobs. The whole city fits in one month only if little else runs. Spreading it over two months, or running the xAI calls with more in flight, also works.

## Assumptions and uncertainties

| # | Assumption or unknown | Value used | Effect if wrong | How to settle |
|---|---|---|---|---|
| 1 | **Google billing: root-only or every tile request** | both shown | $0 vs $1,505–3,156 for the city | Cloud console billing report for the #2 and bake-off days (read-only), owner |
| 2 | Retry rate | 35 % | linear in xAI; see the sensitivity row above | measure in Phase 2 with #38 |
| 3 | Share of retries that need a new render | 50–100 % | ±20 % of Google requests | #34 design: retry in the same job where possible |
| 4 | Warm-session savings | 238 vs 452 requests per frame | ×1.9 on Google worst | log requests per frame in the first #33/#34 run |
| 5 | Request density from two dense views (Centro, Praia) | 0.0034–0.0035 per m² | likely an **overestimate** for sea, river and forest cells: Boca da Barra and Cibratel needed 15–25 % fewer requests than Centro in #2 | as 4 |
| 6 | 4 m level ≈ half the requests | ×0.5 | one pair of measurements | as 4 |
| 7 | 2k with the reference costs $0.10 | not measured | small | first 2k call logs it |
| 8 | Each extra (neighbour) input costs $0.01–0.03 | one measurement at $0.01 | +$26 to +$78 for the city | first neighbour-conditioned call logs it |
| 9 | Average of 2 neighbour inputs | assumption | linear in the neighbour surcharge | #34 |
| 10 | xAI covered by subscription | not verified | $0 vs $105–209 for the city | owner checks console.x.ai |
| 11 | Trial credit left | ≈ $285 worst case | — | Cloud console, owner |
| 12 | Render time ~15 s per 256 m frame, scaled by frame area | assumption | Actions minutes only | #33 |
| 13 | Prices as read on 2026-11-27 | — | — | re-read before a big run |

The cell counts come from #4. That grid is still an open PR, and its own uncertainties apply: an estimated inland edge, and the unmapped Loty / Jardim Coronel.

## Phasing

| Step | Cells | xAI (pay-as-you-go) | Google worst | Gate before it |
|---|---|---|---|---|
| Phase 2: Centro (#46) | 37 | $4 | $63–138 | billing question answered; daily quota set |
| Phase 2: Praia dos Sonhos + Boca da Barra (#47) | 57 | $6 | $97–212 | Phase 2 retry rate and requests per frame measured |
| Phase 6 (#76, #77, #78) | 875 | $95 | $1,351–2,812 | best-case billing confirmed, **or** funding for the worst case, **or** the 4 m level ($717–1,467 for Phase 6) |

Phase 2 is the natural measuring run: it replaces assumptions 2, 3, 4 and 5 with real numbers before Phase 6 is committed.
- **Budget:** about $10 of xAI plus $0 to $344 of Google.
- **Size:** 127 calls, so it splits into many runs under the ~$5 per-run cap.
- **Caps:** the job runner (#34) must keep hard caps per run.

## Hosting (later, not yet incurred)

**Owner decision (2026-11-27):** hosting is deferred, so none of it is in the totals above and none of it has been spent.
- **Tile storage and CDN (#29, Cloudflare R2):** moved to Phase 2.
- **Server (#30, Fly.io or VPS):** moved to Phase 3.

| Item | When | What drives the cost | Estimate |
|---|---|---|---|
| R2 bucket + CDN domain for tiles (#29) | Phase 2 | Stored GB (the stitched city is 0.78 Gpx at z 8, 4,319 pyramid tiles with content, #4), plus reads | **Not estimated.** ⚠ R2's free tier and prices were not checked for this page. Phase 2 is only 94 cells, so it is likely small. |
| Kept stylized candidates from re-rolls (ADR-003) | Phase 2 onward | Up to 3 extra candidates per re-rolled cell | Not estimated; same R2 pricing |
| Server for live data (#30) | Phase 3 | Instance size and hours | **Not estimated.** No plan chosen yet. |

#29 and #30 should each add their own numbers to this section when they start. Hosting is recurring, unlike generation, so it needs its own monthly figure and its own funding line. Nothing in this project may sign up for an auto-renewing paid plan.

## Funding note

Small SF is paid for out of pocket. Its [About page](https://smallsf.com/about) says "every tile is an image-model call I pay for out of pocket". Readers chip in with donations or offers of API credits, and some gifts paid for whole named neighbourhoods. Itaverso can do the same, and the cost model gives the numbers to ask for:

- **The xAI part is small.** It is about $10 for Phase 2 and about $105 for the city at the baseline. Credits or a donation of that size cover the drawing, if the subscription doesn't already.
- **The Google part only needs funding if billing is per tile.** In that case, a neighbourhood-sized gift is about $60–200 of Google per phase area at 2 m detail. A "sponsor a bairro" model, like Small SF's named neighbourhoods, fits this.
- **API credits are the cleanest gift.** Donated xAI credits, or a future Google Maps Platform credit, avoid handling money.
  - ⚠ Whether Google offers credits for a project like this is not verified.
  - Any request to Google draws attention to a use ADR-001 already flags as a terms risk.
- **Not yet decided by the owner:** whether to accept donations at all, through what channel, and how to credit donors on the About page (#71).

## Reproduce

```sh
python3 tools/cost-model/cost_model.py                                 # the tables above
python3 tools/cost-model/cost_model.py --set retries.styleRetryRate=0.5
python3 tools/cost-model/cost_model.py --set google.lod4Factor=0.4 --json
```

Change inputs in `params.json`, not in this page. After a real run, update `retries`, `google.measured` and `xai.usdPerCall` from its logs, re-run the script and paste the new output here.

## Sources and terms

| Source | Used for | Terms / notes |
|---|---|---|
| [Google Maps Platform pricing](https://developers.google.com/maps/billing-and-pricing/pricing) | Photorealistic 3D Tiles SKU C6E1-98B2-DBD0: 1,000 free a month, then $6.00 / $5.10 / $4.20 / $3.30 / $2.40 per 1,000 by monthly volume | read 2026-11-27; billable-event question open (#2) |
| [xAI rate limits](https://docs.x.ai/docs/key-information/consumption-and-rate-limits), [xAI billing](https://docs.x.ai/console/billing) | image rate limits, prepaid credits | read 2026-11-27 |
| #16 bake-off logs (PR #95) | $ per call, latency, Google requests per view | measured |
| #2 spike (`3d-tiles/README.md`) | Google requests per 400 m view | measured |
| #4 grid (PR #96) | cells per phase area and per resolution | OSM-derived, ODbL |
| [Small SF About](https://smallsf.com/about) | funding model | read 2026-11-27 |
