#!/usr/bin/env bash
set -euo pipefail
cargo build --locked --release -p inkcommons-gen-cli
cargo build --locked --release -p inkcommons-gen-wasm --target wasm32-unknown-unknown
mkdir -p dist
wasm-bindgen --target web --out-dir dist --out-name bindings target/wasm32-unknown-unknown/release/inkcommons_gen_wasm.wasm
unset GODEBUG
GOMAXPROCS=1 node_modules/.bin/tsc --target ES2022 --module ES2022 --moduleResolution bundler --declaration --strict --skipLibCheck --lib ES2022,DOM,DOM.Iterable --outDir dist --rootDir playground playground/*.ts
cp playground/{index.html,style.css} playground/vendor/* dist/
node scripts/notices.mjs
node scripts/cache.mjs
