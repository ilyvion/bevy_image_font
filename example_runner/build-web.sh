#!/usr/bin/env bash
# Builds the web examples into example_runner/dist: the gallery page at
# dist/index.html and the example runner at dist/run/. Thumbnails go in
# dist/thumbnails/; see screenshots.mjs.
#
# Usage: example_runner/build-web.sh
#
# Requires Trunk (https://trunkrs.dev) and the wasm32-unknown-unknown target.
# Serve dist with any static file server to try it, e.g.
# `python3 -m http.server -d example_runner/dist`.
set -euo pipefail

cd "$(dirname "$0")"

trunk build --release --dist dist/run --public-url ./
# Fonts and images the tests load, which no example uses.
rm -rf dist/run/assets/tests
rm -f dist/run/.trunk-lock
cp gallery/* dist/
