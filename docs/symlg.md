# Symbol layout before writing

SymLG is a separate export of the intended two-dimensional notation. Generate the exercise first. Keep its `icg/1` record as the source for replay, assumptions and semantic evidence. A graph contains visible symbols and their spatial relationships only. It carries no trace ordinals, segmentation, coordinates, timing or sample IDs. Only the prompt ID links these representations. A future alignment of actual strokes needs independent evidence.

## Export

The playground uses the same selection as **Download JSONL**. **SymLG** downloads one `<id>.lg`. **SymLG ZIP** keeps one file per reference in selection order, including both members of each contrast. Skipped references are excluded under the usual selection rules. Text prompts have no mathematical layout.

```sh
cli=target/release/inkcommons-gen-cli
echo '{"topic":"sums","seed":"83"}' | "$cli" generate | "$cli" symlg > sum.lg
echo '{"strategy":"adversarial","count":4,"seed":"91"}' | "$cli" generate | "$cli" symlg-zip > contrasts.zip
```

The native and web transports validate the complete input against a deterministic replay before exporting. They reject duplicate IDs, incomplete or reordered pairs, text and unsupported presentations. The single-file command requires exactly one record. Commands buffer the output so no partial archive is emitted on error. Use new paths because shell redirection truncates an existing file before the command runs.

```ts
import { Generators } from './api.js'
const host = new Generators()
const sheet = await host.generate({ topic: 'indices', count: 4, seed: '7' })
const { name, bytes } = await host.exportSymLG(sheet.records)
host.cancel()
```

The Rust entry point `inkcommons_gen_math::symlg(&expr, "stacked")` also accepts `"inline"`. It validates the expression and renders its Presentation MathML internally. No external markup, handwriting, model, third-party formula collection or graph service is used. It returns a graph string. The transports additionally insert the verified prompt ID as a comment.

## InkCommons layout conventions

The vocabulary is `inkcommons-math/2`. A node line such as `O, s0, x, 1.0` gives a local identifier, symbol and unit reference weight. A relation like `R, s0, s1, Sup, 1.0` places the child at the superscript of its parent. Weights indicate a specified reference. They have no statistical interpretation.

* Each digit has its own node. Function names form single symbols. A printed multiplication dot is a node, while implicit multiplication simply joins the two factors. Printed parentheses are retained.
* A row links its baseline symbols with `Right`. After a superscript or subscript, the next baseline symbol attaches to the base. Both `Sub` and `Sup` may share a base.
* A stacked fraction is a bar labelled `-` with `Above` and `Below` children. The inline notation uses its visible slash and fences. A square root has an `Inside` row. A sum has `Below` and `Above` limits and continues to the right with the summand.
* IDs start at `s0` for every graph. Child rows are numbered during descent before continuing on the baseline. Graph equality can be checked by following labelled paths. This verifies layout agreement only.

The application currently exports only structures produced by its mathematical and scientific renderers. It does not import arbitrary label graphs or infer strokes.
