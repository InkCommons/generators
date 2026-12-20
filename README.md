# InkCommons Generators

Generate a reference to copy by hand, inspect its construction and export a replayable session. Everything needed for generation runs on the device. The playground collects no strokes.

[Short recording](examples/playground.mp4) · [Sample sheet](examples/gallery.html) · [500 references](examples/references.jsonl) · [Exact configurations](examples/replay.json) · [Design](docs/design.md) · [Verification](docs/verification.md)

[Export SymLG](docs/symlg.md) to preserve the intended layout before writing. Select one reference for a standalone .lg file or multiple references for a ZIP. This leaves the JSONL replay format unchanged.

![A matched pair in the playground](examples/screens/adversarial.png)

## Run locally

Use stable Rust 1.98.1 with the wasm32-unknown-unknown target, wasm-bindgen-cli 0.2.130, Node 24.7.0 and Bun 1.3.10. Rustup reads the toolchain file. Cargo.lock and bun.lock pin the build. Installation and building may use package registries. The deployed application has no package or rules service.

```sh
cargo install --locked --version 0.2.130 wasm-bindgen-cli
bun install --frozen-lockfile --ignore-scripts
bash scripts/build.sh
node scripts/serve.mjs
```

Open http://127.0.0.1:8080/generators/ and wait for **Offline ready**. Serve the contents of `dist/` together under any HTTPS directory ending in a slash with the correct JavaScript and application/wasm MIME types. Use `tar -C dist -czf generators-static.tgz .` to package the release. The service worker hashes all runtime files and its own source. Close old tabs to activate an update. Local browser storage eviction can remove the cache.

Select a domain and strategy. Edit the seed or roll a new one and press **Generate session**. Arrow keys move between references. Replay starts the displayed session again with its original settings. Select marks complete requests. Download exports the selection or, with nothing selected, all unskipped requests. Skipping and navigating keep the generated sequence intact. In a progression, **Level up** moves to the next band or requests a session starting there. Cancel terminates the worker and keeps the previous sheet.

## Support

| Domain | Topics | Modes | Strategies |
| --- | --- | --- | --- |
| mathematics | arithmetic, rational, polynomial, powers, functions, indices, sums | expression, open, identity, evaluated | random, balanced, coverage, progressive, adversarial |
| physics | mechanics, circuits | expression, model | random, balanced, coverage, progressive |
| engineering | circuits, control | expression, model | random, balanced, coverage, progressive |
| scientific | union of the three scientific topics | expression, model | random, balanced, coverage, progressive |
| natural-language | motion, observation in fr or en | expression, emitted as text | random, balanced, coverage, progressive |

Mathematics M1 includes bounded real expressions, reduced rationals, real functions, comparisons, indexed sequences and finite sums. Open conditions need a free name. Evaluations use closed integer and rational arithmetic. The two identity rules exclude binders. Contrasts select their own topics. Progressive mathematics chooses its own families. Progression and contrasts require expression mode. Mathematical and scientific progressions require stacked notation. The [design note](docs/design.md) lists the remaining restrictions. M2 calculus and products and M3 vectors, matrices, sets and logic remain future work.

The portable engines are `probabilistic-grammar` and `constraint-based`. A hybrid web host can optionally ask a locally installed language model to select a generated sentence. No model or model downloads ship here.

## Rust and CLI

Each crate builds by name, e.g. `cargo test --locked -p inkcommons-gen-math`. Only science depends on another domain. It shares the typed expression AST and validator. Domain clients can call the portable scheduler directly.

```rust
use inkcommons_gen_core::{run, Config};
use inkcommons_gen_math::Math;
let config = Config { seed: "27".into(), count: 6, ..Config::default() };
let batch = run(&Math, &config, |_| {}).unwrap();
assert_eq!(batch.records.len(), 6);
```

```sh
cargo build --locked --release -p inkcommons-gen-cli
cli=target/release/inkcommons-gen-cli
echo '{"seed":"27","count":6,"topic":"sums"}' | "$cli" generate > prompts.jsonl
"$cli" validate < prompts.jsonl
"$cli" replay < prompts.jsonl
echo '{"strategy":"coverage","count":20}' | "$cli" coverage
echo '{"engine":"constraint-based","goals":{"radical":1,"fraction":0},"topic":"functions"}' | "$cli" batch
```

`generate` writes JSONL on stdout and the report on stderr. `batch` returns both in one object. Invalid configurations fail. For a valid but exhausted session, inspect `report.exhaustion` and `report.accepted` before using a partial result. Validation replays the config including the adaptive prefix and checks full record equality. One call accepts up to 1,000 records, 128 KiB per line, 64 MiB total and 256,000 configured attempts across consecutive sessions.

## Browser host

```ts
import { Generators, attachReference } from './api.js'
const host = new Generators()
const sheet = await host.generate({
  seed: '9007199254740993', domain: 'engineering', topic: 'control',
  strategy: 'balanced', mode: 'model', count: 3
}, completed => console.log(completed))
const lines = host.export(sheet.records)
await host.validate(lines) // rejects on invalid input
const [reference] = await host.replay(lines)
const annotated = attachReference('<ink xmlns="http://www.w3.org/2003/InkML"/>', reference)
host.cancel()
```

Use one host per concurrent request. `cancel()` also releases idle worker resources. Pass an original or replay-validated reference to the adapter. It adds escaped top-level prompt-id and reference-latex or reference-text annotations, preserving trace elements. It creates no sample ID or alignment. Keep the original file if byte preservation matters because XML serialization can change whitespace and prefixes.

For optional hybrid text selection, call `chooseTextLocally(records, localRuntime, signal)`. Supply a trusted on-device runtime with the `LocalLanguageModel` interface in [api.ts](playground/api.ts). The adapter checks availability, creates a session only on demand and accepts only a candidate index. Store the selected reference to reproduce the choice. The model's ranking has no determinism guarantee. The playground never invokes it.

[JSON Schema](schema/icg-v1.schema.json) describes one record. Keep the exact Git revision alongside exports. `icg/1` identifies the interchange and grammar generation, while a revision fixes the precise sampling and presentation implementation. The release includes the STIX Two Math font under its [SIL Open Font License](playground/vendor/OFL.txt).

## Licensing

The six Rust crates, browser code and project scripts are available under the
[MIT license](LICENSE). STIX Two Math retains its [SIL Open Font License](playground/vendor/OFL.txt).
Keep `LICENSE`, `OFL.txt` and `THIRD_PARTY_NOTICES.txt` with the static distribution.

Build a release from a clean checkout. The build obtains its full revision
from Git. For a verified source archive without Git metadata, set
`GENERATORS_COMMIT` to the corresponding full commit SHA. Run
`node scripts/notices.mjs` to regenerate the Wasm notices independently
with Cargo and the locked sources available. The script includes build
dependencies and stops on unreviewed license expressions.
