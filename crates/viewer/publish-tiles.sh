#!/usr/bin/env bash
# Publishes the map pyramid to Cloudflare R2 behind the CDN (#29) and points the built site at it.
#
#   publish-tiles.sh <dist>      (in CI, after the smoke test; deploys only)
#
# Tiles are content-addressed and immutable: dist/assets/tiles/z/x/y.webp is uploaded once as
# t/z/x/y-<hash>.webp, where <hash> is its input hash from manifest.txt (crates/tiler). Keys that
# already exist in the bucket are skipped, so a redeploy uploads only the tiles that changed. Every
# object gets `Cache-Control: public, max-age=31536000, immutable`.
#
# After uploading and verifying the public host serves a sample tile with CORS, stale keys are
# pruned safely per prefix when PRUNE_STALE=1: keep = new_manifest ∪ live_manifest (fetched from
# LIVE_SITE_URL), deleting only `have \ keep` in batches of <= 1000. If fetching the live manifest
# fails (first deploy, offline, or new layer), pruning is skipped with a warning.
#
# Then it adds <meta name="itaverso-tiles"> to the page (web/loader.js reads it), and drops the
# WebP tiles from the Pages artifact, which keeps only manifests. Without the R2 secrets it
# changes nothing and the site keeps its local tiles.
#
# Env: R2_ACCOUNT_ID, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY (secrets), R2_BUCKET, TILE_HOST
# (e.g. https://tiles.jonathanperis.dev), PRUNE_STALE (default 1), LIVE_SITE_URL
# (default https://jonathanperis.dev/itaverso). Needs the aws CLI and python3 (both preinstalled on GitHub runners).
set -euo pipefail
DIST="${1:?usage: publish-tiles.sh <dist>}"
TILES="$DIST/assets/tiles"
if [[ -z "${R2_ACCESS_KEY_ID:-}" || -z "${R2_SECRET_ACCESS_KEY:-}" || -z "${R2_ACCOUNT_ID:-}" || -z "${R2_BUCKET:-}" || -z "${TILE_HOST:-}" ]]; then
  echo "R2 not configured; the site keeps its local tiles"
  exit 0
fi
[[ -f "$TILES/manifest.txt" ]] || { echo "no $TILES/manifest.txt" >&2; exit 1; }
export AWS_ACCESS_KEY_ID="$R2_ACCESS_KEY_ID" AWS_SECRET_ACCESS_KEY="$R2_SECRET_ACCESS_KEY" AWS_DEFAULT_REGION=auto
EP="https://${R2_ACCOUNT_ID}.r2.cloudflarestorage.com"
TILE_HOST="${TILE_HOST%/}"
PRUNE_STALE="${PRUNE_STALE:-1}"
LIVE_SITE_URL="${LIVE_SITE_URL:-https://jonathanperis.dev/itaverso}"
LIVE_SITE_URL="${LIVE_SITE_URL%/}"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

sync_and_prune_prefix() {
  local prefix="$1" manifest_file="$2" live_manifest_rel="$3"
  local src_dir
  src_dir="$(dirname "$manifest_file")"

  : > "$work/have-$prefix.raw"
  local token="" next_token
  while :; do
    if [[ -n "$token" ]]; then
      aws s3api list-objects-v2 --endpoint-url "$EP" --bucket "$R2_BUCKET" --prefix "${prefix}/" \
        --no-paginate --output json --continuation-token "$token" > "$work/page-$prefix.json"
    else
      aws s3api list-objects-v2 --endpoint-url "$EP" --bucket "$R2_BUCKET" --prefix "${prefix}/" \
        --no-paginate --output json > "$work/page-$prefix.json"
    fi
    next_token=$(python3 - "$work/page-$prefix.json" "$work/have-$prefix.raw" <<'PY'
import json, sys
page_path, out_path = sys.argv[1], sys.argv[2]
with open(page_path, "r", encoding="utf-8") as f:
    data = json.load(f)
with open(out_path, "a", encoding="utf-8") as out:
    for obj in data.get("Contents") or []:
        key = obj.get("Key")
        if key:
            out.write(key + "\n")
if data.get("IsTruncated") and data.get("NextContinuationToken"):
    print(data["NextContinuationToken"], end="")
PY
    )
    [[ -n "$next_token" ]] || break
    [[ "$next_token" != "$token" ]] || { echo "list-objects-v2 pagination stalled for $prefix/" >&2; exit 1; }
    token="$next_token"
  done
  LC_ALL=C sort -u "$work/have-$prefix.raw" > "$work/have-$prefix"

  awk -v p="$prefix" '
    /^[[:space:]]*$/ || /^[[:space:]]*#/ { next }
    NF >= 4 { print p "/" $1 "/" $2 "/" $3 "-" $4 ".webp\t" $1 "/" $2 "/" $3 ".webp" }
  ' "$manifest_file" > "$work/map-$prefix"

  local total new sample=""
  total=$(wc -l < "$work/map-$prefix" | tr -d ' ')
  if (( total > 0 )); then
    sample=$(head -n 1 "$work/map-$prefix" | cut -f1)
  fi

  cut -f1 "$work/map-$prefix" | LC_ALL=C sort -u > "$work/new-$prefix"
  LC_ALL=C comm -23 "$work/new-$prefix" "$work/have-$prefix" > "$work/missing-$prefix"
  new=$(wc -l < "$work/missing-$prefix" | tr -d ' ')

  mkdir -p "$work/up-$prefix"
  if (( new > 0 )); then
    python3 - "$work/missing-$prefix" "$work/map-$prefix" "$src_dir" "$work/up-$prefix" <<'PY'
import os, shutil, sys

missing_path, map_path, src_dir, dst_root = sys.argv[1:5]
with open(missing_path, "r", encoding="utf-8") as f:
    missing = {line.rstrip("\n") for line in f if line.rstrip("\n")}

made_dirs = set()
with open(map_path, "r", encoding="utf-8") as f:
    for line in f:
        line = line.rstrip("\n")
        if not line:
            continue
        key, src_rel = line.split("\t", 1)
        if key not in missing:
            continue
        missing.remove(key)
        dst = os.path.join(dst_root, key)
        parent = os.path.dirname(dst)
        if parent not in made_dirs:
            os.makedirs(parent, exist_ok=True)
            made_dirs.add(parent)
        src = os.path.join(src_dir, src_rel)
        try:
            os.link(src, dst)
        except OSError:
            shutil.copy2(src, dst)
PY
  fi
  echo "prefix $prefix/: $total in the manifest, $new to upload, $((total - new)) already in R2"

  if (( new > 0 )); then
    aws s3 cp "$work/up-$prefix/" "s3://$R2_BUCKET/" --recursive --endpoint-url "$EP" --only-show-errors \
      --content-type image/webp --cache-control "public, max-age=31536000, immutable"
  fi

  if (( total > 0 )); then
    # the public host must serve a tile, with CORS for the site, before switching or pruning
    local code
    code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Origin: https://jonathanperis.dev' "$TILE_HOST/$sample")
    [[ "$code" == 200 ]] || { echo "tile host check failed ($prefix/): $TILE_HOST/$sample -> HTTP $code" >&2; exit 1; }
    curl -s -D - -o /dev/null -H 'Origin: https://jonathanperis.dev' "$TILE_HOST/$sample" \
      | grep -qi '^access-control-allow-origin:' || { echo "tile host sends no CORS header ($prefix/)" >&2; exit 1; }
  fi

  if [[ "$PRUNE_STALE" == "1" ]] && (( total > 0 )); then
    local live_url="${LIVE_SITE_URL}/assets/tiles/${live_manifest_rel}"
    if ! curl -fsSL "$live_url" -o "$work/live-manifest-$prefix"; then
      echo "::warning::could not fetch live manifest ($live_url); skipping stale-key pruning for $prefix/"
    elif grep -qiE '<html|<!doctype' "$work/live-manifest-$prefix"; then
      echo "::warning::live manifest ($live_url) looks like HTML; skipping stale-key pruning for $prefix/"
    else
      awk -v p="$prefix" '
        /^[[:space:]]*$/ || /^[[:space:]]*#/ { next }
        NF >= 4 && $1 ~ /^[0-9]+$/ && $2 ~ /^[0-9]+$/ && $3 ~ /^[0-9]+$/ {
          print p "/" $1 "/" $2 "/" $3 "-" $4 ".webp"
        }
      ' "$work/live-manifest-$prefix" > "$work/live-keys-$prefix"
      LC_ALL=C sort -u "$work/new-$prefix" "$work/live-keys-$prefix" > "$work/keep-$prefix"
      LC_ALL=C comm -23 "$work/have-$prefix" "$work/keep-$prefix" > "$work/prune-$prefix"
      local prune_count
      prune_count=$(wc -l < "$work/prune-$prefix" | tr -d ' ')
      if (( prune_count > 0 )); then
        mkdir -p "$work/del-$prefix"
        split -a 4 -l 1000 "$work/prune-$prefix" "$work/del-$prefix/chunk-"
        local chunk
        for chunk in "$work/del-$prefix"/chunk-*; do
          python3 -c 'import json,sys; keys=[l.rstrip("\n") for l in sys.stdin if l.rstrip("\n")]; print(json.dumps({"Objects":[{"Key":k} for k in keys]}))' < "$chunk" > "$chunk.json"
          aws s3api delete-objects --endpoint-url "$EP" --bucket "$R2_BUCKET" --delete "file://$chunk.json" >/dev/null
        done
        echo "pruned $prefix/: $prune_count stale key(s) deleted"
      else
        echo "pruned $prefix/: 0 stale keys"
      fi
    fi
  fi
}

sync_and_prune_prefix t "$TILES/manifest.txt" "manifest.txt"

TAG="<meta name=\"itaverso-tiles\" content=\"$TILE_HOST\">" perl -0pi -e 's#</head>#$ENV{TAG}\n</head>#' "$DIST/index.html"
grep -q 'name="itaverso-tiles"' "$DIST/index.html"

if [[ -f "$TILES/depth/manifest.txt" ]]; then
  sync_and_prune_prefix d "$TILES/depth/manifest.txt" "depth/manifest.txt"
fi
if [[ -f "$TILES/aux/manifest.txt" ]]; then
  sync_and_prune_prefix x "$TILES/aux/manifest.txt" "aux/manifest.txt"
elif [[ -f "$TILES/x/manifest.txt" ]]; then
  sync_and_prune_prefix x "$TILES/x/manifest.txt" "x/manifest.txt"
fi
if [[ -f "$TILES/e/manifest.txt" ]]; then
  sync_and_prune_prefix e "$TILES/e/manifest.txt" "e/manifest.txt"
elif [[ -f "$TILES/lightmap/manifest.txt" ]]; then
  sync_and_prune_prefix e "$TILES/lightmap/manifest.txt" "lightmap/manifest.txt"
elif [[ -f "$TILES/night/manifest.txt" ]]; then
  sync_and_prune_prefix e "$TILES/night/manifest.txt" "night/manifest.txt"
fi
if [[ -f "$TILES/fg/manifest.txt" ]]; then
  sync_and_prune_prefix fg "$TILES/fg/manifest.txt" "fg/manifest.txt"
fi

find "$TILES" -name '*.webp' -delete
find "$TILES" -mindepth 1 -type d -empty -delete
echo "site now reads tiles from $TILE_HOST; Pages artifact keeps only manifests ($(du -sh "$DIST" | cut -f1) total)"
