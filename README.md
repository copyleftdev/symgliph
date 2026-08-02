<div align="center">
  <img src="site/glyph-mark.svg" width="88" height="88" alt="Symgliph geometric context glyph">
  <h1>Symgliph</h1>
  <p><strong>Compress the attention. Keep the truth.</strong></p>
  <p>
    <a href="https://symgliph.org/">Project site</a> ·
    <a href="spec/symgliph-context-glyph-v0.1.md">SCGP-0.1 specification</a> ·
    <a href="https://huggingface.co/datasets/codetestcode/semantic-routing-gold">Gold dataset</a>
  </p>
  <p>
    <a href="https://github.com/copyleftdev/symgliph/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/copyleftdev/symgliph/actions/workflows/ci.yml/badge.svg"></a>
    <a href="https://crates.io/crates/symgliph"><img alt="crates.io" src="https://img.shields.io/crates/v/symgliph.svg"></a>
    <a href="https://docs.rs/symgliph"><img alt="docs.rs" src="https://docs.rs/symgliph/badge.svg"></a>
    <a href="LICENSE-MIT"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-7e291d.svg"></a>
  </p>
</div>

> [!IMPORTANT]
> Symgliph is an experimental reference implementation and SCGP-0.1 is a draft
> protocol. The conformance suite is normative for this draft; model-quality
> findings remain scoped experiments.

Symgliph compiles a file corpus into a **verifiable visual glyph artifact**. The
glyph is not magical compression and does not pretend to contain every source
byte. It combines:

- a deterministic manifest of included files;
- a domain-separated BLAKE3 corpus root;
- a separately versioned semantic graph and semantic root;
- a compact SVG whose identity marks come from that root;
- structural geometry derived from corpus and symbol metrics; and
- a source index that resolves byte ranges only after verifying their file.

This is the first proof of a larger idea: **compiled context**—a visual identity,
compressed theory, and exact expansion path for a corpus.

## Formal specification

The normative protocol is published as the
[`Symgliph Context Glyph Protocol 0.1`](spec/symgliph-context-glyph-v0.1.md).
Its package includes JSON Schemas, deterministic cross-implementation test
vectors, negative fail-closed cases, and an executable conformance gate:

```console
spec/validate.sh
```

Protocol conformance is deliberately separate from model-quality claims. The
specification proves compatible construction and verification; benchmarks prove
retrieval and answer behavior for a declared dataset and model configuration.

## Quick start

```console
cargo run -- build ./my-corpus
cargo run -- verify ./my-corpus
cargo run -- inspect ./my-corpus --kind function
cargo run -- references ./my-corpus --kind calls
cargo run -- references ./my-corpus --unresolved
cargo run -- pack ./my-corpus --query "how is the glyph rendered?" --max-tokens 4000
cargo run -- prove-context ./my-corpus --query "how is the glyph rendered?"
```

The build command writes:

```text
my-corpus/.symglyph/
├── glyph.svg
├── manifest.json
└── manifest.symglyph
```

Hidden paths are excluded by default, so the generated `.symglyph` directory is
not accidentally included in subsequent builds. Use `--include-hidden` only with
an output directory outside the corpus.

## Library API

```rust
use symgliph::{CorpusBuilder, GlyphRenderer, SourceIndex};

let manifest = CorpusBuilder::new("./my-corpus").build()?;
let svg = GlyphRenderer::default().render(&manifest);

let function = manifest.semantics.nodes
    .iter()
    .find(|node| node.kind == "function")
    .expect("the corpus contains a function")
    .id
    .clone();
let index = SourceIndex::new("./my-corpus", manifest);
let evidence = index.read_node(&function)?;
# Ok::<(), symgliph::Error>(())
```

## AI context and token cost

The SVG or hash cannot teach a model the corpus by itself. Token savings come
from using the artifact as a verified retrieval address space: Symgliph selects
semantic nodes relevant to a question, expands graph neighbors, verifies the
current source bytes against the manifest, and emits only the evidence that
fits a hard token ceiling.

```rust
use symgliph::{ContextEngine, ContextRequest, CorpusBuilder};

let manifest = CorpusBuilder::new("./my-corpus").build()?;
let engine = ContextEngine::new("./my-corpus", manifest);
let packet = engine.pack(&ContextRequest::new("where is authorization checked?"))?;
assert!(packet.prompt_tokens <= packet.max_tokens);
// Send packet.prompt to the model and retain packet.evidence for citations.
# Ok::<(), symgliph::Error>(())
```

`prompt_tokens` is counted with `o200k_base`, not estimated from characters.
Every excerpt carries its node ID, exact byte range, full-file digest, and
excerpt digest. If a selected file changed after compilation, packing fails
instead of sending stale or unverified context.

For local model/tool bridges, `symgliph serve` reads newline-delimited JSON-RPC
from stdin and writes one response per line:

```json
{"jsonrpc":"2.0","id":1,"method":"context.pack","params":{"query":"render glyph","max_tokens":2000,"max_nodes":8}}
```

Available methods are `context.describe`, `context.pack`, and `context.proof`.
The proof method compares the packet with a deterministic baseline that sends
every non-binary corpus file. This measures input-token reduction; actual API
cost depends on the provider, model, cached-input policy, tool-call overhead,
and the number of follow-up expansions.
The exact contract, threat model, and current measurements are in
[`docs/context.md`](docs/context.md).

Run the fail-closed proof gate against this project or another corpus:

```console
scripts/context-proof.sh . "How does CorpusBuilder build and verify the semantic graph?"
```

For a paid end-to-end A/B proof through multiple OpenRouter models, enable the
optional HTTP feature and provide the credential file explicitly:

```console
cargo run --features openrouter --bin symgliph-openrouter-proof -- . \
  --env-file /path/to/openrouter.env
```

The runner sends the same three source-code questions to Claude Haiku 4.5,
Gemini 2.5 Flash, and GPT-4.1 Mini using both full and packed context. A blinded
judge scores both answers against fixed rubrics. The report includes native
provider token usage, billed credits, latency, answers, provenance, and every
individual pass/fail assertion. This command spends API credit; its default
report path is `.symglyph/openrouter-proof.json`.

## Enterprise Context Efficiency Benchmark

[`ECEB-0.1`](spec/eceb-v0.1.md) measures the minimum verified,
policy-permitted context that preserves task quality. It treats provenance,
access policy, token budget, answer constraints, and repeated context identity
as mandatory gates, then reports tokens, cost, latency, and quality as a metric
vector rather than hiding failures inside one score.

The checked-in enterprise conformance seed crosses code, an RFC, an operations
runbook, and pull-request history while a semantically similar payroll document
acts as restricted evidence. Run the complete positive and negative gate:

```console
scripts/eceb-conformance.sh
```

Or evaluate any schema-valid recorded run:

```console
cargo run -- evaluate-eceb \
  datasets/eceb-v0.1/benchmark.json \
  datasets/eceb-v0.1/runs/conformance-pass.json \
  --corpus datasets/eceb-v0.1/corpus
```

The seed deterministically reports 86.51% mean input-token reduction and 79.40%
mean synthetic-cost reduction across two tasks. Those values prove the evaluator
and its fail-closed gates; they are explicitly not empirical model-performance
claims. See [`datasets/eceb-v0.1`](datasets/eceb-v0.1/) for the benchmark, run,
expected report, source corpus, and claim boundary.

## Artifact contract

For a corpus `X`, this release produces:

```text
A(X) = (corpus root, semantic graph, semantic root, SVG glyph, source index)
```

The corpus root commits to the inclusion policy, sorted portable paths, file
sizes, and exact file digests. The semantic root independently commits to the
analyzer versions, definitions, references, resolved graph edges, and exact
source ranges. The SVG embeds both roots and the schema as machine-readable
attributes. Its inner resolution ring shows what fraction of extracted
references were linked without ambiguity. The manifest is the bridge between
the compact visual object and exact source.

`manifest.json` is intended for inspection and interchange.
`manifest.symglyph` is a versioned Postcard artifact with an explicit payload
length and BLAKE3 checksum. The CLI prefers the binary artifact for verification
and accepts either format through `--manifest`.

The built-in Tree-sitter Rust analyzer currently extracts functions, structs,
enums, traits, type aliases, constants, statics, modules, implementations,
macros, and imports. Nested definitions are connected with `contains` edges.
Calls, macro invocations, and import targets are retained as references. A
reference becomes an edge only when the corpus contains one unambiguous target;
otherwise it remains explicitly unresolved.

When the corpus root contains `Cargo.toml`, Symgliph uses `cargo metadata
--no-deps` to namespace workspace symbols, resolve `crate::` paths and local
import aliases, and distinguish direct dependency references from unknown ones.
No project code or build script is executed. Use
`CorpusBuilder::discover_cargo(false)` for a syntax-only build.
[`Analyzer`](https://docs.rs/symgliph/latest/symgliph/trait.Analyzer.html) is the
extension boundary for additional languages and domain-specific analysis.
The built-in Markdown analyzer creates a document node and exact
heading-delimited section nodes. This lets large prompt libraries retrieve
late constraints and output instructions without treating Markdown as code.

To reproduce the external Fabric-pattern experiment using a local Fabric
checkout and OpenRouter credential file:

```console
scripts/fabric-proof.sh /path/to/Fabric /path/to/openrouter.env
```

The script deterministically selects 24 patterns, compiles them as a separate
corpus, and runs six pattern-recovery questions through three model providers.
It spends API credit and retains both the subset provenance and detailed report
under `.symglyph/`.

To run the stronger blind-discovery variant, where answerers receive only an
unnamed user goal:

```console
scripts/fabric-discovery-proof.sh /path/to/Fabric /path/to/openrouter.env
```

This adds one batched semantic-search pass over the compiled pattern documents,
injects only the top three candidate names into verified context packing, and
asserts semantic recall, source retrieval, exact final selection, token and
cost reduction, completion, and quality noninferiority. The six-case benchmark
is [`benchmarks/fabric-discovery.json`](benchmarks/fabric-discovery.json); the
methodology and measured result are in [`docs/context.md`](docs/context.md).

## Semantic-routing golden dataset

The optional `golden` feature builds and validates linked Hugging Face dataset
packages for blind routing rather than flattening everything into prompt/answer
pairs:

```console
cargo run --features golden --bin symgliph-golden -- build-fabric \
  --subset .symglyph/fabric-subsets/befdfeefb2402db706f4b54165b8a47ef2cedbad-24 \
  --proof .symglyph/fabric-discovery-openrouter-proof-befdfeefb240.json
```

The checked-in Fabric seed contains corpus, queries, qrels, exact evidence,
hard negatives, provenance, a deterministic dataset root, and a fail-closed
validation report. It is explicitly designated `collection_tier: gold`, while
expert adjudication remains an independent status. `scripts/toolret-golden.sh`
imports the pinned 44,453-tool ToolRet corpus locally, but marks it
non-publishable because its aggregate Hub
repositories do not declare a license. The complete schema, current counts,
merge workflow, and expert-adjudication path are in
[`docs/golden-set.md`](docs/golden-set.md).

## Million-line scale gate

```console
scripts/scale-gate.sh
```

The gate deterministically generates one million lines of Rust, builds and
round-trips the complete artifact, measures JSON and binary sizes, constructs
secondary indexes, runs 100,000 name and ID queries, and captures peak RSS.
Thresholds and corpus size can be overridden with `SYMGLIPH_SCALE_*` and
`SYMGLIPH_MAX_*` environment variables defined in the script.
The methodology, current measurements, and caveats are recorded in
[`docs/scale.md`](docs/scale.md).

## Design principles

1. **Honest:** pixels alone are not claimed to reconstruct the corpus.
2. **Deterministic:** unchanged included bytes and policy produce one root.
3. **Verifiable:** resolved evidence is checked against its recorded digest.
4. **Portable:** manifests use ordered records and forward-slash paths.
5. **Inspectable:** JSON and SVG are open, plain-text formats.
6. **Small core:** visualization code uses the standard library rather than a
   large graphics framework.

## License

Licensed under either Apache License 2.0 or the MIT license, at your option.

## Community and security

Contributions are welcome through [`CONTRIBUTING.md`](CONTRIBUTING.md). Please
use private GitHub Security Advisories for vulnerabilities as described in
[`SECURITY.md`](SECURITY.md). Participation is governed by the
[`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
