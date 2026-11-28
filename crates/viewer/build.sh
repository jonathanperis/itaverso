#!/usr/bin/env bash
# Builds the full static site into ./dist (or $OUT):
#   dist/index.html, loader.js       tiny JS loader + stats overlay
#   dist/tiles.js, tile-worker.js    tile fetch queue + browser-native WebP decode (#135)
#   dist/viewurl.js                  ?view= formatting for the live URL and share links (#41)
#   dist/webgpu/viewer{.js,_bg.wasm} Bevy built with the `webgpu` feature
#   dist/webgl2/viewer{.js,_bg.wasm} Bevy built with the `webgl2` feature
#   dist/assets/tiles/               the map pyramid built by crates/tiler (#36): z/x/y.webp,
#                                    manifest.txt, pyramid.json
#   dist/assets/sprites.png, shaders benchmark sprite atlas (crates/gen-tiles) and shader
#   dist/progress/                   public progress page (#37), if $PROGRESS is set
#   dist/sizes.json                  raw / gzip / brotli size of each build
#
# Inputs:
#   PYRAMID=<dir>   output of `itaverso-tiler build` (required)
#   PROGRESS=<dir>  output of `itaverso-tiler progress` (optional)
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
PROGRESS="${PROGRESS:-}"
[[ -n "$PYRAMID" && -f "$PYRAMID/manifest.txt" ]] || {
  echo "PYRAMID must point at a pyramid built by itaverso-tiler (dir with manifest.txt); see README.md" >&2
  exit 1
}

rm -rf "$OUT"
mkdir -p "$OUT/assets/tiles"

echo "==> map pyramid from $PYRAMID"
cp -R "$PYRAMID"/. "$OUT/assets/tiles/"
if [[ -n "$PROGRESS" ]]; then
  echo "==> progress page from $PROGRESS"
  mkdir -p "$OUT/progress"
  cp -R "$PROGRESS"/. "$OUT/progress/"
fi

echo "==> benchmark sprite atlas"
gen="$(mktemp -d)"
cargo run --quiet --release -p itaverso-gen-tiles -- "$gen"
cp "$gen/sprites.png" "$OUT/assets/"
rm -rf "$gen"
cp -R web/assets/shaders "$OUT/assets/"
cp web/index.html web/loader.js web/viewurl.js web/tiles.js web/tile-worker.js "$OUT/"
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
  wasm-opt -Oz --strip-debug --strip-producers \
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
