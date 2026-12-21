#!/bin/sh
# Builds the browser version into web/dist/index.html: one self-contained
# file with the WebAssembly module embedded, so it works from any web host
# or straight off disk.
#
#   rustup target add wasm32-unknown-unknown    (once)
#   sh web/build.sh
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
mkdir -p dist
cp target/wasm32-unknown-unknown/release/zack_web.wasm dist/zack.wasm
python3 embed.py dist/zack.wasm index.html dist/index.html
