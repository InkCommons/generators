# Verification of the initial workspace

Run from the root with the toolchain in the README. Playwright's matching Chromium and FFmpeg are needed for the media checks. Only the recording step uses the system FFmpeg encoder.

```sh
bun install --frozen-lockfile --ignore-scripts
node_modules/.bin/playwright install chromium
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --locked -p inkcommons-gen-wasm --target wasm32-unknown-unknown -- -D warnings
cargo test --workspace --locked
RUSTDOCFLAGS=-Dwarnings cargo doc --locked --workspace --no-deps
node_modules/.bin/prettier --check 'playground/*.{ts,css,html,js}' 'tests/*.mjs' 'scripts/*.mjs'
node scripts/schema.mjs
bash scripts/build.sh
node tests/acceptance.mjs
node tests/browser.mjs
node scripts/record.mjs
ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames,duration examples/playground.mp4
```

The scripts generate their inputs from source and fixed configurations. Acceptance overwrites the sample sheet, configurations and JSONL. The browser tests write screenshots. The recording script regenerates the MP4.

## Native results

20 Rust tests passed. They include property-based replay, all 64 binary trees over four leaves and four operations, malformed inputs, forged conclusions and substitutions, scope and sign errors, dimensions and a finite coverage problem. The latter covers a and b once each, proves c unavailable and reports exhaustion on the third distinct request. The integer sampler test specifies 24,300–25,700 first-bin draws in 100,000 trials at weights 1, 0, 3. The two-function grammar permits 2,870–3,130 sine roots in 4,000 draws at 3 to 1 with other functions disabled. Both tolerances passed. These checks are regression guards.

The main sweep used seeds 10000 through 10199 and 50 requested slots per seed across five strategies, mathematics and scientific domains. The harness varies level, mode, depth, width and nodes. Of 10,000 requested positions, 9,976 were filled and 24 remained unfilled under the attempt cap. The latter include the unattempted suffix of a stopped random batch. All shortfalls occurred in closed arithmetic. The last failures involved already reduced terms and the two-digit budget. The 2,000 pair requests contributed a second member each. All 11,976 records passed schema validation, deterministic replay and the Rust semantic checker independent of the sampler. Zero invalid accepted records were found. There were 53,585 candidate attempts and 30,655 rejected candidates, including 661 presentation collisions (1.23% of attempts). Valid coverage candidates that lost selection explain the difference between attempts minus rejections and filled requests.

A separate 500-request session gave 500 different presentations with 284 distinct patterns. The equal-weight five-family allocation on 103 requests was 21, 21, 21, 20, 20. Both languages passed additional schema checks.

## Sample export

The [five configurations](../examples/replay.json) yield 100 records each, with 50 paired requests in the final group. Every group has 211 inventory targets, including three excluded relation roots. Unresolved pairs include syntactically conceivable combinations blocked by topic, root selection or budget. Percentages over this superset would give misleading estimates of attainable coverage.

| Session | Patterns | Covered | Pending | Unreachable | Unresolved | Duplicate candidates |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| random | 74 | 127 | 0 | 3 | 81 | 1 |
| balanced | 71 | 104 | 0 | 3 | 104 | 2 |
| coverage | 66 | 158 | 3 | 3 | 47 | 2 |
| progressive | 64 | 113 | 0 | 3 | 95 | 0 |
| adversarial | 30 | 33 | 0 | 3 | 175 | 0 |

## Browser results

Linux x86-64 on an Intel Pentium Gold 8505, one logical CPU via taskset, Chromium headless 153.0.8010.12. Browser timings include local worker messaging. A fresh context used a loopback HTTP subpath. The cold measurement ends at the first visible MathML node. Warm timings are nearest-rank percentiles across 100 six-request batches with different strategies, domains and seeds. They describe this run only.

Cold start took 640 ms. Warm generation took 2.4 ms at the median and 7.1 ms at the 95th percentile. The sum of individually gzipped static files excluding TypeScript declaration files was 779,153 bytes.

The same 100 configurations produced byte-equal native and Wasm batch JSON including adaptive order. Chromium parsed and laid out 500 fresh MathML records at both 360 and 1280 pixels without parser errors, MathML errors or measured container overflow. The checks cover progress cancellation, worker restart, active reference preservation, quota distribution, coverage reset, progression, contrast edits, model tampering, XML escaping, pair downloads and offline reload. No external URL was observed. Local text selection used a test double. No language model ran. Other browsers, screen readers and native app hosts remain untested.

[Screenshots](../examples/screens/) and the [H.264 recording](../examples/playground.mp4) use the local browser app.
