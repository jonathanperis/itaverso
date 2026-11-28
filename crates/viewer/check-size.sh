#!/usr/bin/env bash
# Fails if any viewer build (viewer_bg.wasm + viewer.js) is over the download budget.
#
#   crates/viewer/check-size.sh [dist/sizes.json]
#
# Budget: 8 MB compressed per build (ADR-002). We check the gzip -9 size because GitHub Pages
# serves gzip, not brotli; brotli is printed for reference. BUDGET_BYTES overrides the limit.
set -euo pipefail
cd "$(dirname "$0")"
SIZES="${1:-dist/sizes.json}"
BUDGET_BYTES="${BUDGET_BYTES:-8000000}"

fail=0
for backend in $(jq -r 'keys[]' "$SIZES"); do
  gz=$(jq -r ".\"$backend\".gz" "$SIZES")
  br=$(jq -r ".\"$backend\".br" "$SIZES")
  pct=$(( gz * 100 / BUDGET_BYTES ))
  if (( gz > BUDGET_BYTES )); then
    echo "FAIL $backend: gzip $gz B > budget $BUDGET_BYTES B (brotli $br B)"
    fail=1
  else
    echo "ok   $backend: gzip $gz B = $pct % of budget $BUDGET_BYTES B (brotli $br B)"
  fi
done
exit "$fail"
