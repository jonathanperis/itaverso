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

# Read the backend list first: a failing command substitution inside a `for` list is not
# caught by `set -e`, and would leave the loop empty and the check passing.
backends=$(jq -er 'keys[]' "$SIZES") || { echo "FAIL: cannot read backends from $SIZES"; exit 1; }
[[ -n "$backends" ]] || { echo "FAIL: no builds listed in $SIZES"; exit 1; }

fail=0
for backend in $backends; do
  gz=$(jq -er ".\"$backend\".gz" "$SIZES") || { echo "FAIL $backend: no gzip size"; exit 1; }
  br=$(jq -r ".\"$backend\".br // \"?\"" "$SIZES")
  [[ "$gz" =~ ^[0-9]+$ ]] || { echo "FAIL $backend: gzip size is not a number: $gz"; exit 1; }
  pct=$(( gz * 100 / BUDGET_BYTES ))
  if (( gz > BUDGET_BYTES )); then
    echo "FAIL $backend: gzip $gz B > budget $BUDGET_BYTES B (brotli $br B)"
    fail=1
  else
    echo "ok   $backend: gzip $gz B = $pct % of budget $BUDGET_BYTES B (brotli $br B)"
  fi
done
exit "$fail"
