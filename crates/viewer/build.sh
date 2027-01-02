#!/usr/bin/env bash
# Builds the full static site into ./dist (or $OUT):
#   dist/index.html, loader.js       tiny JS loader + stats overlay
#   dist/tiles.js, tile-worker.js    tile fetch queue + browser-native WebP decode (#135)
#   dist/viewurl.js                  ?view= formatting for the live URL and share links (#41)
#   dist/places.js                   building hit test, highlight and info panel (#42)
#   dist/search.js                   search sheet and shared lists (#43)
#   dist/live.js                     live layers WebSocket (#155), loaded only with a server
#   dist/report.js                   cookieless error & load-timing reporter (#73)
#   dist/tier.js                     adaptive low-end mobile tier detection (#70)
#   dist/webgpu/viewer{.js,_bg.wasm} Bevy built with the `webgpu` feature
#   dist/webgl2/viewer{.js,_bg.wasm} Bevy built with the `webgl2` feature
#   dist/assets/tiles/               the map pyramid built by crates/tiler (#36): z/x/y.webp,
#                                    manifest.txt, pyramid.json; optional depth/ pyramid (#68)
#   dist/assets/sprites.png, shaders benchmark sprite atlas (crates/gen-tiles) and shader
#   dist/assets/planes.png           live aircraft atlas (crates/gen-tiles, #58)
#   dist/assets/ships.png            live vessel atlas (crates/gen-tiles, #57)
#   dist/assets/easter_eggs.png      landmarks & seasonal celebration sprites (#79)
#   dist/assets/beach.png            beach life sprite atlas (crates/gen-tiles, #67)
#   dist/progress/                   public progress page (#37), if $PROGRESS is set
#   dist/assets/places/              clickable buildings (#42) from tools/places, if $PLACES is set
#                                    (otherwise an empty index, so the map just has none)
#   dist/sizes.json                  raw / gzip / brotli size of each build
#
# Inputs:
#   PYRAMID=<dir>   output of `itaverso-tiler build` (required)
#   DEPTH=<dir>     optional output of `itaverso-tiler depth` (#68; defaults to $PYRAMID/depth if present)
#   PROGRESS=<dir>  output of `itaverso-tiler progress` (optional)
#   PLACES=<dir>    output of `tools/places/build_places.py` (optional)
# See README.md for how to build both from the `tiles` branch.
#
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli (same version as the
# wasm-bindgen crate in Cargo.lock), wasm-opt (binaryen), brotli, gzip.
#
# Build artifacts go to the workspace target dir (../../target, or $CARGO_TARGET_DIR) with the
# `wasm-release` profile from the workspace Cargo.toml. The two backends have different bevy
# features, so cargo keeps both sets of compiled dependencies side by side.
set -euo pipefail
cd "$(dirname "$0")"
OUT="${OUT:-dist}"
TARGET_DIR="${CARGO_TARGET_DIR:-../../target}"
PROFILE=wasm-release
BACKENDS="${BACKENDS:-webgpu webgl2}"

PYRAMID="${PYRAMID:-}"
DEPTH="${DEPTH:-}"
AUX="${AUX:-}"
NIGHT="${NIGHT:-}"
FG="${FG:-}"
PROGRESS="${PROGRESS:-}"
PLACES="${PLACES:-}"
[[ -n "$PYRAMID" && -f "$PYRAMID/manifest.txt" ]] || {
  echo "PYRAMID must point at a pyramid built by itaverso-tiler (dir with manifest.txt); see README.md" >&2
  exit 1
}

rm -rf "$OUT"
mkdir -p "$OUT/assets/tiles"

echo "==> map pyramid from $PYRAMID"
cp -R "$PYRAMID"/. "$OUT/assets/tiles/"
if [[ -n "$DEPTH" ]]; then
  [[ -f "$DEPTH/manifest.txt" ]] || { echo "DEPTH=$DEPTH has no manifest.txt" >&2; exit 1; }
  echo "==> depth pyramid from $DEPTH"
  mkdir -p "$OUT/assets/tiles/depth"
  cp -R "$DEPTH"/. "$OUT/assets/tiles/depth/"
fi
if [[ -n "$AUX" ]]; then
  [[ -f "$AUX/manifest.txt" ]] || { echo "AUX=$AUX has no manifest.txt" >&2; exit 1; }
  echo "==> aux pyramid from $AUX"
  mkdir -p "$OUT/assets/tiles/aux"
  cp -R "$AUX"/. "$OUT/assets/tiles/aux/"
fi
if [[ -n "$NIGHT" ]]; then
  [[ -f "$NIGHT/manifest.txt" ]] || { echo "NIGHT=$NIGHT has no manifest.txt" >&2; exit 1; }
  echo "==> night pyramid from $NIGHT"
  mkdir -p "$OUT/assets/tiles/e"
  cp -R "$NIGHT"/. "$OUT/assets/tiles/e/"
fi
if [[ -n "$FG" ]]; then
  [[ -f "$FG/manifest.txt" ]] || { echo "FG=$FG has no manifest.txt" >&2; exit 1; }
  echo "==> fg pyramid from $FG"
  mkdir -p "$OUT/assets/tiles/fg"
  cp -R "$FG"/. "$OUT/assets/tiles/fg/"
fi
for layer_tag in "depth:depth/manifest.txt" "aux:aux/manifest.txt" "night:e/manifest.txt" "fg:fg/manifest.txt"; do
  key="${layer_tag%%:*}"
  rel="${layer_tag#*:}"
  if [[ -f "$OUT/assets/tiles/$rel" ]] && ! grep -q "^# ${key} " "$OUT/assets/tiles/manifest.txt"; then
    { printf '# %s %s\n' "$key" "$rel"; cat "$OUT/assets/tiles/manifest.txt"; } > "$OUT/assets/tiles/manifest.txt.tmp"
    mv "$OUT/assets/tiles/manifest.txt.tmp" "$OUT/assets/tiles/manifest.txt"
  fi
done
if [[ -n "$PROGRESS" ]]; then
  echo "==> progress page from $PROGRESS"
  mkdir -p "$OUT/progress"
  cp -R "$PROGRESS"/. "$OUT/progress/"
fi

mkdir -p "$OUT/assets/places"
if [[ -n "$PLACES" ]]; then
  [[ -f "$PLACES/index.json" ]] || { echo "PLACES=$PLACES has no index.json" >&2; exit 1; }
  echo "==> places from $PLACES"
  cp -R "$PLACES"/. "$OUT/assets/places/"
else
  echo '{"v":1,"region":2048,"regions":[]}' > "$OUT/assets/places/index.json"
fi
# search (#43): an empty index without places data, so the sheet just has nothing to find
[[ -f "$OUT/assets/places/search.json" ]] || echo '{"v":1,"f":[],"list":[]}' > "$OUT/assets/places/search.json"
if [[ -d "web/assets/places/art" ]]; then
  echo "==> landmark & cutout art from web/assets/places/art"
  mkdir -p "$OUT/assets/places/art"
  cp -R web/assets/places/art/. "$OUT/assets/places/art/"
fi

echo "==> benchmark, plane, ship, easter-egg, and beach sprite atlases"
gen="$(mktemp -d)"
gen_args=("$gen")
have_all_sprites=true
for sprite in planes planes_low ships ships_low easter_eggs easter_eggs_low beach beach_low; do
  if [[ ! -f "web/assets/sprites/$sprite.png" ]]; then
    have_all_sprites=false
    break
  fi
done
if $have_all_sprites; then
  gen_args=(--only-benchmark "$gen")
fi
cargo run --quiet --release -p itaverso-gen-tiles -- "${gen_args[@]}"
cp "$gen"/*.png "$OUT/assets/"
rm -rf "$gen"
if compgen -G "web/assets/sprites/*.png" > /dev/null; then
  cp web/assets/sprites/*.png "$OUT/assets/"
fi
cp -R web/assets/shaders "$OUT/assets/"
cp web/index.html web/loader.js web/tier.js web/viewurl.js web/places.js web/search.js web/live.js web/report.js web/tiles.js web/tile-worker.js "$OUT/"
# Site metadata: favicons, app icons, web manifest and the social preview image (og-image.jpg,
# made from stylized tiles only).
cp -R web/meta/. "$OUT/"

sizes="{"
for backend in $BACKENDS; do
  echo "==> building $backend"
  cargo build -p itaverso-viewer --profile "$PROFILE" --target wasm32-unknown-unknown \
    --no-default-features --features "$backend"
  wasm-bindgen --target web --no-typescript --out-dir "$OUT/$backend" --out-name viewer \
    "$TARGET_DIR/wasm32-unknown-unknown/$PROFILE/itaverso-viewer.wasm"
  wasm-opt -Oz --converge --strip-debug --strip-producers \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "$OUT/$backend/viewer_bg.wasm" -o "$OUT/$backend/viewer_bg.wasm"

  raw=$(( $(wc -c < "$OUT/$backend/viewer_bg.wasm") + $(wc -c < "$OUT/$backend/viewer.js") ))
  gz=$(( $(gzip -9c "$OUT/$backend/viewer_bg.wasm" | wc -c) + $(gzip -9c "$OUT/$backend/viewer.js" | wc -c) ))
  br=$(( $(brotli -q 11 -c "$OUT/$backend/viewer_bg.wasm" | wc -c) + $(brotli -q 11 -c "$OUT/$backend/viewer.js" | wc -c) ))
  sizes="$sizes\"$backend\":{\"raw\":$raw,\"gz\":$gz,\"br\":$br},"
  printf '    %-7s raw %8d B   gzip -9 %8d B   brotli -q11 %8d B\n' "$backend" "$raw" "$gz" "$br"
done
echo "${sizes%,}}" > "$OUT/sizes.json"
echo "==> wrote $OUT ($(du -sh "$OUT" | cut -f1))"
cat "$OUT/sizes.json"
