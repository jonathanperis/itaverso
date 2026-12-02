# Source bucket: pipeline images in private R2 (#142)

- **Code:** [`pipeline/sourcesync.mjs`](../pipeline/sourcesync.mjs), with a small S3 client in [`pipeline/s3.mjs`](../pipeline/s3.mjs) (SigV4, no dependencies). Tests: [`pipeline/test-sourcesync.mjs`](../pipeline/test-sourcesync.mjs), against a local mock S3 that checks every signature.
- **Bucket:** `R2_SOURCE_BUCKET` (`itaverso-source`). It is private: no public access and no domain. It is not the public map bucket `itaverso-tiles` (#29).
- **Credentials:** repository secrets `R2_SOURCE_ACCESS_KEY_ID` and `R2_SOURCE_SECRET_ACCESS_KEY` (Object Read & Write on this bucket only). The endpoint is built from `R2_ACCOUNT_ID`. They are passed only to the steps that pull or push, and are never logged.
- **Cost:** free. The data is about 0.8 GB, inside the 10 GB free tier. R2 has no egress fees, and a run makes a few thousand class B (read) operations at most.

## What lives where

| Where | What |
|---|---|
| Bucket, under `tiles/` | Every pipeline image, with the branch's old layout: `<area>/x*_y*.webp` frames, `base/b*_*.webp` base frames, `<area>/history/*.webp` kept candidates, `stitched/<area>/x*_y*.webp` and `stitched/base/b*_*.webp` cores, the previews (`<area>/preview.jpg`, `phase2-preview.jpg`, `stitched/phase2-seams.jpg`) and the QA contact sheets (`qa/<area>.jpg`, continued in `qa/<area>-2.jpg` when an area is too tall for one JPEG). |
| `tiles` branch | The metadata: `coverage.json`, `ledger.jsonl`, `runs/`, `COVERAGE.md`, `stitched/index.json`, `base/index.json`, `qa/README.md`, `qa/sheets.json`, `qa/audit.{md,json}`, `qa/photo-audit.{md,json}`, `qa/photo-audit-calibration.json`, `atlas.{gpkg,geojson}`, and **`objects.json`**. |
| `tiles` branch, small images | The QA crops `qa/audit/<cell>.jpg` and `qa/photo-audit/<cell>.jpg` (about 13 MB, rewritten only when a cell changes). They stay in git so that `qa/audit.md` and `qa/photo-audit.md` render on GitHub. |

`tiles/objects.json` lists every bucket image, one per line: its key (without `tiles/`), size, SHA-256 and MD5 (the ETag of a single-part upload). The format is in the header of `sourcesync.mjs`.

Only stylized output goes to the bucket. Raw Google renders exist only in `$WORK_DIR`, never under `TILES_DIR/tiles`. Any image there that is outside the layout is refused before anything is uploaded (`classify()` in `sourcesync.mjs`). Each workflow's always-run step still deletes the work dir (ADR-001).

## How the workflows use it

Each job checks out the `tiles` branch **metadata only** into `tiles-git`: a sparse, blobless checkout that leaves out every `.webp` and `.jpg` except the QA crops. Then:

1. **`sourcesync.mjs pull`** copies that metadata into `TILES_DIR` (`tiles-out`). It downloads only the image sets the job needs, and only the files whose local copy is missing or has a different SHA-256 from `objects.json`:

   | Workflow | Sets |
   |---|---|
   | Generate tiles | `frames`, or `all` when it also stitches |
   | Stitch tiles and QA | `all` (the stitch reuses its stored cores and previews, the QA sheets read the candidates) |
   | Audit tiles against photos | `stitched` |
   | Viewer | `frames,stitched`, and only on a pyramid cache miss (the cache key is `sourcesync.mjs key` over those entries) |

   The pull runs before any paid call. Without `objects.json`, or with an object missing from the bucket, it fails loudly.
2. The pipeline runs unchanged on `TILES_DIR`.
3. **`sourcesync.mjs push`** runs first in the push step:
   - It uploads the new or changed images, then updates `objects.json`.
   - An image of a pulled set that is gone locally (say, a frame that moved to `history/`) leaves the list.
   - Images of sets the job never pulled stay listed.
   - It then copies the metadata back into `tiles-git`.
   - Only after it succeeds does the step commit, so the metadata never points at an object the bucket does not have.
4. The step's guard regex refuses every staged file except that workflow's metadata (and the QA crops). The FIFO `queue` job, the deletion of transient Google imagery and the hard caps are unchanged.

If a push uploads and then its commit does not land, the bucket holds bytes newer than `objects.json`. The next pull uses the bucket copy and logs a warning, and the next push records it.

Until the branch is slimmed, the branch still tracks old copies of the images. The sparse checkout never materializes them, and `git add` never stages them, so they stay frozen at the switch. Slimming the branch and rewriting its history is a separate step, and it needs the owner's OK (#142).

## Re-sync (one shot, after this switch lands)

The bucket got a copy of `tiles/` at `0e202bc`. The branch has moved since, and it has no `objects.json` yet. So, once, after the switch is merged:

1. Make sure no Generate, Stitch or photo audit run is queued or running. A run started before `objects.json` exists fails at its pull, before any paid call, and pushes nothing.
2. Run **Actions → Source bucket re-sync (free) → Run workflow** on `main`, with the defaults. It is the [`source-resync.yml`](../.github/workflows/source-resync.yml) workflow, and it:
   - waits in the same FIFO queue;
   - checks out the full branch HEAD;
   - uploads each image whose bucket copy is missing or differs (size or MD5 ETag);
   - writes `objects.json` and verifies the bucket against it: every object present with its size and MD5, and the object count and bytes equal to the list and to the branch;
   - commits `tiles/objects.json`, and only that file, to the `tiles` branch.

   The run summary has the verification table.
3. Optionally, run it again with `verify_only` and `prune` on. This deletes the objects under `tiles/` that are not listed: files deleted from the branch since `0e202bc`, and the QA crops, which now live in git.

A second full re-sync refuses once `objects.json` exists, because the branch's images are stale by then. `verify_only` is always safe.

The same steps work from a laptop:

```sh
export R2_ACCOUNT_ID=… R2_SOURCE_BUCKET=itaverso-source R2_SOURCE_ACCESS_KEY_ID=… R2_SOURCE_SECRET_ACCESS_KEY=…
git worktree add /tmp/tiles-full origin/tiles
node pipeline/sourcesync.mjs resync --from /tmp/tiles-full    # writes /tmp/tiles-full/tiles/objects.json
node pipeline/sourcesync.mjs verify --dir /tmp/tiles-full
```

## Looking at the contact sheets and previews

`qa/README.md` names each contact sheet, for example `qa/centro.jpg`. To open one, make a presigned link, valid for 1 hour by default:

```sh
R2_ACCOUNT_ID=… R2_SOURCE_BUCKET=itaverso-source R2_SOURCE_ACCESS_KEY_ID=… R2_SOURCE_SECRET_ACCESS_KEY=… \
  node pipeline/sourcesync.mjs presign qa/centro.jpg
```

Anyone with the link can read that one object until it expires, so keep it out of public places. The Cloudflare dashboard (R2 → `itaverso-source` → `tiles/qa/`) works too. The QA crops linked from `qa/audit.md` and `qa/photo-audit.md` are still in git and render on GitHub.

## Working locally

To pull the working set into a local `tiles-out`, with the bucket variables above exported:

```sh
git fetch origin tiles && mkdir -p /tmp/tiles-git && git archive origin/tiles tiles | tar -x -C /tmp/tiles-git
node pipeline/sourcesync.mjs pull --git /tmp/tiles-git --dir tiles-out --only all
```

`pull` copies only the metadata and the QA crops from `--git`. Any old images in that archive are ignored, and the current ones come from the bucket.
