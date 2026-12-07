---
name: itaverso-pipeline
description: >-
  Operate Itaverso tile generation, seam stitching, photo audits, xAI weekly
  quota checks, XAI_PAUSED_UNTIL gates, and Google 3D Tiles cost guardrails.
  Use this skill before dispatching or modifying any pipeline or viewer workflow.
---

# Itaverso Pipeline Operations

Tile generation and photo audits spend real quota and money. Always check quotas,
pause gates, and ADR-001 rules before dispatching any paid workflow.

## 1. xAI Shared Weekly Pool & `XAI_PAUSED_UNTIL`

Grok API tile generation, Cursor Bugbot PR reviews, and Grok Build all draw from
**one shared weekly included budget** on the owner's xAI account (no credit balance,
and auto top-up must **never** be enabled).

1. **Before every paid xAI dispatch**, log into `grok.com` in the preview browser
   and fetch `/dashboard/api/dashboard/v2/usage-status?scope=user`. Read:
   - `weeklyIncludedUsage.usedCents`
   - `weeklyIncludedUsage.budgetCents`
   - `weeklyIncludedUsage.resetsAt`
   - `weeklyIncludedUsageByProduct`
2. **Size the batch conservatively**: `max_xai_images * ~$0.08` worst case must keep
   total weekly usage under **95%**, leaving headroom for Cursor Bugbot PR reviews.
3. **Stop at >= 95% from any source**:
   ```sh
   gh variable set XAI_PAUSED_UNTIL --repo jonathanperis/itaverso --body "<resetsAt ISO-8601>"
   ```
   While `XAI_PAUSED_UNTIL` is in the future, `pipeline/generate.mjs` and the
   workspace `PreToolUse` hook refuse paid **xAI** calls. Explicit `tile-gemini-*`
   prompts (`provider: "gemini"`, e.g. `tile-gemini-v1-inland-nb`,
   `tile-gemini-v1-forest-nb`, `tile-gemini-v1-urban-nb`, `tile-gemini-v1-coast-nb`)
   use `GEMINI_API_KEY` instead and remain allowed while xAI is paused (subject to
   Google AI Ultra monthly GCP credit headroom and `deploy=false` review).
4. **Resume only after reset**: verify the reset on the usage dashboard, then clear
   the variable:
   ```sh
   gh variable delete XAI_PAUSED_UNTIL --repo jonathanperis/itaverso
   ```

## 2. Google 3D Tiles & Cost Guardrails (ADR-001)

- **Raw renders stay transient**: raw Google 3D Tiles renders and 2D satellite
  crops exist only in `$RUNNER_TEMP/work` or memory during a job and are deleted
  immediately. Never commit, upload, publish, log, or display them (spike
  artifacts expire in at most 1 day).
- **Stored outputs**: stylized frames/cores live in private R2 bucket
  `R2_SOURCE_BUCKET` (`itaverso-source`, via `pipeline/sourcesync.mjs`); metadata
  and numeric audit scores live on the `tiles` branch.
- **Cumulative cap & no auto-renew**: the cumulative Google free-trial worst-case
  cap is **~US$ 325** (with no auto-upgrade or recurring paid plan ever enabled).

## 3. Workflows Matrix (Paid vs. Free)

| Workflow | Cost / APIs | Purpose & Guardrails |
|---|---|---|
| `.github/workflows/generate-tiles.yml` | **Paid** (Google + xAI) | Manual dispatch; honors `XAI_PAUSED_UNTIL` and hard `max_xai_images` cap |
| `.github/workflows/style-bakeoff.yml` | **Paid** (Google + xAI) | Manual dispatch; prompt/model bake-off with hard caps |
| `.github/workflows/xai-smoke-test.yml` | **Paid** (xAI) | Manual dispatch; single-call xAI connectivity check |
| `.github/workflows/photo-audit.yml` | **Paid** (Google only, $0 xAI) | Manual dispatch; per-tile audit vs. transient 3D/2D imagery |
| `.github/workflows/3d-tiles-coverage.yml` | **Paid** (Google only) | Manual dispatch; transient coverage spot-check (<= 1 day artifacts) |
| `.github/workflows/google-tiles-smoke-test.yml` | **Paid** (Google only) | Manual dispatch; Map Tiles API smoke check |
| `.github/workflows/stitch-tiles.yml` | **Free** | Rebuilds `tiles/stitched/`, water composites, QA sheets, and `atlas` |
| `.github/workflows/viewer.yml` | **Free** | Builds pyramid + Bevy wasm (`<= 8 MB`), smoke-tests, deploys Pages |
| `.github/workflows/source-resync.yml` | **Free** | Syncs images between `tiles` branch and `R2_SOURCE_BUCKET` |
| `.github/workflows/ci.yml` | **Free** | Rust `fmt`, `clippy -D warnings`, and `cargo test` |
| `.github/workflows/pipeline-ci.yml` | **Free** | `pipeline/test.mjs` + mock S3 sync tests (`PIPELINE_MOCK=1`) |
| `.github/workflows/server-image.yml` | **Free** | Builds `itaverso-server` container image on GHCR (manual/tag) |

## 4. Standard Redraw-to-Publish Cycle

1. **Preflight**: verify `XAI_PAUSED_UNTIL`, xAI weekly percentage (< 95%), and Google remaining cap.
2. **Generate**: dispatch `generate-tiles.yml` with bounded `max_xai_images`; record batch counts and spend on the tracking issue.
3. **Stitch**: run `stitch-tiles.yml` (free) to composite water/beaches, equalize green tone, build QA sheets, and update `tiles/atlas.*`.
4. **Audit**: run `photo-audit.yml` (Google only, no xAI) and review `tiles/qa/photo-audit.md` + stylized crops.
5. **Visual Review & Record**: inspect flagged cells by eye and record acceptances/marks via `stitch-tiles.yml` (`mark` input).
6. **Publish & Live Sweep**: dispatch `viewer.yml` (free) to rebuild the pyramid and deploy to `https://jonathanperis.dev/itaverso/`, then run a live viewer sweep.

## References

- [ADR-001: Base Imagery](../../../docs/adr/001-base-imagery.md)
- [ADR-003: Image Model](../../../docs/adr/003-image-model.md)
- [Stitched Tiles & Seam Rules](../../../docs/stitched-tiles.md)
- [Photo Audit](../../../docs/photo-audit.md)
- [Source Bucket Sync](../../../docs/source-bucket.md)
