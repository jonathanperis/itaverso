#!/usr/bin/env bash
# Builds the full static site into ./dist (or $OUT):
#   dist/index.html, loader.js       tiny JS loader + stats overlay
#   dist/webgpu/viewer{.js,_bg.wasm} Bevy built with the `webgpu` feature
#   dist/webgl2/viewer{.js,_bg.wasm} Bevy built with the `webgl2` feature
#   dist/assets/                     generated tile + depth pyramids, sprite atlas, shader
#   dist/sizes.json                  raw / gzip / brotli size of each build
#
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli (same version as the
# wasm-bindgen crate in Cargo.lock), wasm-opt (binaryen), brotli, gzip.
set -euo pipefail
cd "$(dirname "$0")"
OUT="${OUT:-dist}"
BACKENDS="${BACKENDS:-webgpu webgl2}"

rm -rf "$OUT"
mkdir -p "$OUT"

echo "==> generating placeholder pyramid"
cargo run --quiet --release --manifest-path tools/gen-tiles/Cargo.toml -- "$OUT/assets"
cp -R web/assets/shaders "$OUT/assets/"
cp web/index.html web/loader.js "$OUT/"

sizes="{"
for backend in $BACKENDS; do
  echo "==> building $backend"
  cargo build --release --target wasm32-unknown-unknown --no-default-features --features "$backend" \
    --target-dir "target/$backend"
  wasm-bindgen --target web --no-typescript --out-dir "$OUT/$backend" --out-name viewer \
    "target/$backend/wasm32-unknown-unknown/release/smallita-bevy-viewer.wasm"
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
