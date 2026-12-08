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
# Then it checks one tile through the public host, adds <meta name="itaverso-tiles"> to the page
# (web/loader.js reads it), and drops the WebP tiles from the Pages artifact, which keeps only
# manifest.txt. Without the R2 secrets it changes nothing and the site keeps its local tiles.
#
# Env: R2_ACCOUNT_ID, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY (secrets), R2_BUCKET, TILE_HOST
# (e.g. https://tiles.jonathanperis.dev). Needs the aws CLI (preinstalled on GitHub runners).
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

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
aws s3api list-objects-v2 --endpoint-url "$EP" --bucket "$R2_BUCKET" --prefix t/ \
  --query 'Contents[].Key' --output text | tr '\t' '\n' | grep -v '^None$' | sort -u > "$work/have" || true

total=0 new=0 sample=""
mkdir -p "$work/up"
while read -r z x y h _; do
  [[ -z "$z" || "$z" == \#* ]] && continue
  total=$((total + 1))
  key="t/$z/$x/$y-$h.webp"
  [[ -n "$sample" ]] || sample="$key"
  if ! grep -qxF "$key" "$work/have"; then
    mkdir -p "$work/up/t/$z/$x"
    cp "$TILES/$z/$x/$y.webp" "$work/up/$key"
    new=$((new + 1))
  fi
done < "$TILES/manifest.txt"
echo "tiles: $total in the manifest, $new to upload, $((total - new)) already in R2"

if (( new > 0 )); then
  aws s3 cp "$work/up/" "s3://$R2_BUCKET/" --recursive --endpoint-url "$EP" --only-show-errors \
    --content-type image/webp --cache-control "public, max-age=31536000, immutable"
fi

# the public host must serve a tile, with CORS for the site, before the site switches to it
code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Origin: https://jonathanperis.dev' "$TILE_HOST/$sample")
[[ "$code" == 200 ]] || { echo "tile host check failed: $TILE_HOST/$sample -> HTTP $code" >&2; exit 1; }
curl -s -D - -o /dev/null -H 'Origin: https://jonathanperis.dev' "$TILE_HOST/$sample" \
  | grep -qi '^access-control-allow-origin:' || { echo "tile host sends no CORS header" >&2; exit 1; }

TAG="<meta name=\"itaverso-tiles\" content=\"$TILE_HOST\">" perl -0pi -e 's#</head>#$ENV{TAG}\n</head>#' "$DIST/index.html"
grep -q 'name="itaverso-tiles"' "$DIST/index.html"
find "$TILES" -not -path "$TILES/depth/*" -name '*.webp' -delete
find "$TILES" -mindepth 1 -not -path "$TILES/depth*" -type d -empty -delete

if [[ -f "$TILES/depth/manifest.txt" ]]; then
  aws s3api list-objects-v2 --endpoint-url "$EP" --bucket "$R2_BUCKET" --prefix d/ \
    --query 'Contents[].Key' --output text | tr '\t' '\n' | grep -v '^None$' | sort -u > "$work/have-d" || true
  dtotal=0 dnew=0
  mkdir -p "$work/up-d"
  while read -r z x y h _; do
    [[ -z "$z" || "$z" == \#* ]] && continue
    dtotal=$((dtotal + 1))
    key="d/$z/$x/$y-$h.webp"
    if ! grep -qxF "$key" "$work/have-d"; then
      mkdir -p "$work/up-d/d/$z/$x"
      cp "$TILES/depth/$z/$x/$y.webp" "$work/up-d/$key"
      dnew=$((dnew + 1))
    fi
  done < "$TILES/depth/manifest.txt"
  echo "depth tiles: $dtotal in the manifest, $dnew to upload, $((dtotal - dnew)) already in R2"
  if (( dnew > 0 )); then
    aws s3 cp "$work/up-d/" "s3://$R2_BUCKET/" --recursive --endpoint-url "$EP" --only-show-errors \
      --content-type image/webp --cache-control "public, max-age=31536000, immutable"
  fi
  find "$TILES/depth" -name '*.webp' -delete
  find "$TILES/depth" -mindepth 1 -type d -empty -delete
fi
echo "site now reads tiles from $TILE_HOST; Pages artifact keeps only manifests ($(du -sh "$DIST" | cut -f1) total)"
