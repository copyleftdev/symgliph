# Symgliph Context Glyph Protocol 0.1

Status: **Draft specification**<br>
Short name: **SCGP-0.1**<br>
Specification identifier: `urn:symgliph:spec:context-glyph:0.1`<br>
Last updated: 2026-08-02

## Abstract

The Symgliph Context Glyph Protocol (SCGP) defines how an implementation
compiles a file corpus into four related artifacts:

1. an exact, reproducible corpus identity;
2. a derived semantic graph with independent identity;
3. a deterministic visual glyph carrying those identities; and
4. a source-verifiable, token-budgeted context packet for an AI model.

SCGP does not claim that a visual glyph or digest reconstructs the corpus. The
glyph is a compact identity and structural display. Exact content remains in
the source corpus, addressed through a manifest and verified before expansion.

## 1. Conformance language

The key words **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**,
**SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **NOT RECOMMENDED**, **MAY**, and
**OPTIONAL** in this document are to be interpreted as described by BCP 14
(RFC 2119 and RFC 8174) when, and only when, they appear in all capitals.

An implementation conforms to this draft only when it declares a conformance
class from Section 3 and passes every mandatory vector for that class.

## 2. Terminology

**Corpus**
: A file or directory tree selected as compilation input.

**Portable path**
: A non-empty UTF-8 path relative to the corpus root whose components are
joined with `/` and contain neither a root/prefix component nor `..`.

**File record**
: A portable path, exact byte length, BLAKE3 file digest, and derived metadata.

**Corpus root**
: The domain-separated digest defined in Section 6. It commits to inclusion
policy and exact file identity.

**Semantic graph**
: Ordered analyzer descriptors, semantic nodes, edges, references, and
resolution context derived from the corpus.

**Semantic root**
: The independently versioned digest defined in Section 8.

**Context glyph**
: A deterministic visual fingerprint carrying the corpus and semantic roots.

**Evidence**
: A half-open byte range `[start, end)` read from a file after its complete
current contents match the file digest in the manifest.

**Context packet**
: A model-readable prompt together with roots, budget information, and exact
evidence provenance.

**Profile**
: A versioned set of choices that makes optional or extensible behavior
interoperable.

## 3. Conformance classes

SCGP defines four cumulative conformance classes:

| Class | Name | Required capability |
|---|---|---|
| `I` | Identity | File discovery, manifest construction, corpus root, verification |
| `S` | Semantics | Class I plus semantic graph and semantic root |
| `G` | Glyph | Class S plus deterministic `symgliph.glyph/svg-v1` rendering |
| `C` | Context | Class S plus verified `symgliph.context/v1` packet construction |

Class G and Class C are siblings: an implementation MAY implement either or
both. “Full SCGP-0.1” means Classes I, S, G, and C.

Conformance proves deterministic protocol behavior. It does not prove retrieval
quality, answer quality, generalization, or model-cost reduction.

## 4. Architecture and non-goals

The logical pipeline is:

```text
source bytes -> canonical file records -> corpus root
                                      \-> semantic graph -> semantic root
                                                          \-> SVG glyph
                                                          \-> context packet
```

An implementation MUST treat the corpus root and semantic root as separate
identities. The same exact corpus MAY have different semantic roots when a
declared analyzer version or resolution profile changes.

SCGP-0.1 does not define:

- a reversible encoding of arbitrary corpus bytes into a small image;
- a universal semantic embedding;
- a guarantee that retrieval preserves answer quality;
- a network resolver or permanent storage system; or
- a training procedure that teaches a model to interpret glyph pixels.

## 5. Primitive encodings

SCGP-0.1 uses BLAKE3 with its default unkeyed hash mode. A digest string MUST be
the 64-character lowercase hexadecimal encoding of the 32-byte digest.

`u64le(x)` is the unsigned 64-bit little-endian encoding of `x`.

`lp(b)` is:

```text
u64le(length_in_bytes(b)) || b
```

`opt(s)` is:

```text
00                                  when absent
01 || lp(UTF8(s))                   when present
```

String ordering is ascending lexicographic ordering of UTF-8 bytes. Integer
overflow while representing a byte length or range MUST be an error.

## 6. Identity profile: `symgliph.manifest/v4`

### 6.1 Inclusion policy

The manifest records these Boolean policy values in this order:

1. `include_hidden`;
2. `respect_ignore_files`; and
3. `follow_symbolic_links`.

The default policy is `false`, `true`, `false` respectively.

An implementation MUST apply its declared policy consistently during both
compilation and verification. It MUST NOT include the generated output
directory when that directory falls beneath the corpus root and is excluded by
the declared policy.

Ignore-file syntax and filesystem traversal are platform facilities in 0.1.
For portable conformance vectors, `respect_ignore_files` is true and no ignore
file or symlink is present.

### 6.2 File records

For each included regular file, an implementation MUST record:

- `path`: portable path;
- `digest`: BLAKE3 of the exact file bytes;
- `bytes`: exact byte length;
- `lines`: zero for non-UTF-8 data, otherwise newline count plus one when the
  non-empty file does not end in LF;
- `format`: the implementation’s conservative format label;
- `depth`: number of path components.

File records MUST be sorted by `path` and MUST NOT contain duplicate paths.

`lines`, `format`, and `depth` are derived inspection data. They are protected
indirectly by verification against exact source bytes and the artifact envelope,
but they are not fields of the corpus-root transcript.

### 6.3 Corpus-root transcript

The corpus root is:

```text
H = BLAKE3()
H.update(UTF8("symgliph:corpus:v1") || 00)
H.update(byte(include_hidden))
H.update(byte(respect_ignore_files))
H.update(byte(follow_symbolic_links))

for file in files_sorted_by_path:
    H.update(lp(UTF8(file.path)))
    H.update(u64le(file.bytes))
    H.update(lp(UTF8(file.digest)))

corpus_root = lower_hex(H.finalize())
```

`byte(false)` is `00`; `byte(true)` is `01`.

Although this is a Merkle-style content identity, SCGP-0.1 specifies a
domain-separated ordered transcript rather than a balanced Merkle tree.
Implementations MUST use this transcript exactly when claiming Class I.

### 6.4 Summary

The manifest summary MUST be recomputable from file records. It contains file,
byte, line, binary-file, largest-file, maximum-depth, top-level-entry, and
format counts. A verifier MUST reject internally inconsistent derived summary
values even if the corpus root is correct.

### 6.5 JSON interchange

The JSON form MUST satisfy
[`schema/manifest-v4.schema.json`](schema/manifest-v4.schema.json).
Unknown top-level fields are forbidden in `manifest/v4`. Consumers MUST reject
an unknown manifest schema identifier rather than silently interpreting it as
v4.

JSON member order and insignificant whitespace do not affect protocol identity.
The corpus and semantic roots are computed from their defined transcripts, not
from serialized JSON bytes.

### 6.6 Binary envelope

The optional binary artifact is:

```text
offset  size  meaning
0       8     ASCII "SYMGLYPH"
8       2     envelope version, u16le; value 1
10      8     Postcard payload length, u64le
18      32    BLAKE3 of the payload
50      n     Postcard encoding of the manifest
```

A decoder MUST validate magic, version, exact total length, payload checksum,
and the inner manifest schema before returning a manifest.

## 7. Semantic data model: `symgliph.semantics/v3`

### 7.1 Analyzer descriptors

Each analyzer declares a globally stable `id` and a contract `version`.
Descriptors MUST be sorted, deduplicated, and included in the semantic-root
transcript. An analyzer MUST change its version when its output contract changes
in a way that can alter nodes, spans, references, or resolution.

### 7.2 Byte spans

Every node and reference uses a half-open byte span `[start, end)`. `start` MUST
not exceed `end`, and `end` MUST not exceed the exact file length. Display lines
are one-based and derived from the source.

### 7.3 Nodes

A semantic node contains an analyzer ID, path, optional crate namespace, kind,
name, qualified name, normalized signature, and byte span.

Its identifier is:

```text
BLAKE3(
  "symgliph:semantic-node:v1\0" ||
  lp(analyzer) || lp(file_digest_ascii) || lp(path) ||
  lp(kind) || lp(name) || u64le(start) || u64le(end)
)
```

### 7.4 References

A reference records its containing node when known, relationship kind, target
spelling, optional local binding, span, optional resolved node, and optional
external namespace.

Its identifier is:

```text
BLAKE3(
  "symgliph:semantic-reference:v1\0" ||
  lp(analyzer) || lp(file_digest_ascii) || lp(path) || opt(from) ||
  lp(kind) || lp(target) || u64le(start) || u64le(end)
)
```

A resolver MUST NOT invent an internal edge when more than one eligible target
remains. Ambiguous references remain unresolved. A reference MUST NOT declare
both `resolved_to` and `external_crate`.

### 7.5 Edges and canonical ordering

Edges are directed triples `(from, to, kind)`. Nodes, references, and edges MUST
be sorted by the complete field ordering represented by their JSON data model,
with absent optional values ordered before present values, and deduplicated.
Every edge endpoint MUST name an existing node.

### 7.6 Semantic summary

The semantic summary is derived. Counts and the ordered kind-count map MUST be
recomputed and checked by a verifier. Summary fields are not included directly
in the semantic-root transcript.

## 8. Semantic-root transcript

The semantic root uses the following transcript in canonical collection order:

```text
H.update("symgliph:semantics:v3\0")

for analyzer:
    H.update(lp(analyzer.id))
    H.update(lp(analyzer.version))

for crate:
    H.update(lp(crate.name))
    H.update(lp(crate.package))
    H.update(lp(crate.root))
    for dependency in crate.dependencies_sorted:
        H.update(lp(dependency))

for node:
    H.update(lp(node.id))
    H.update(lp(node.analyzer))
    H.update(lp(node.path))
    H.update(opt(node.crate_name))
    H.update(lp(node.kind))
    H.update(lp(node.name))
    H.update(lp(node.qualified_name))
    H.update(lp(node.signature))
    H.update(u64le(node.span.start))
    H.update(u64le(node.span.end))

for edge:
    H.update(lp(edge.from))
    H.update(lp(edge.to))
    H.update(lp(edge.kind))

for reference:
    H.update(lp(reference.id))
    H.update(lp(reference.analyzer))
    H.update(lp(reference.path))
    H.update(opt(reference.crate_name))
    H.update(opt(reference.from))
    H.update(lp(reference.kind))
    H.update(lp(reference.target))
    H.update(opt(reference.binding))
    H.update(u64le(reference.span.start))
    H.update(u64le(reference.span.end))
    H.update(opt(reference.resolved_to))
    H.update(opt(reference.external_crate))
```

The lowercase hexadecimal final digest is `semantic_root`. Display line numbers
are derived and intentionally absent from the v3 transcript.

## 9. Source verification and expansion

Before returning any source bytes, an implementation MUST:

1. resolve the portable path beneath the bound corpus root;
2. reject absolute paths, parent traversal, and platform prefix components;
3. read the complete current file;
4. compare its BLAKE3 digest to the file record;
5. validate `start <= end <= file_length`; and
6. return exactly `file[start..end]`.

A digest mismatch MUST fail closed. It MUST NOT return stale evidence with a
warning. An excerpt digest MUST be BLAKE3 of the exact returned excerpt.

## 10. Glyph profile: `symgliph.glyph/svg-v1`

### 10.1 Purpose

The SVG glyph is a deterministic visual fingerprint, not a content archive. A
renderer claiming Class G MUST emit an SVG root with:

- `data-glyph-profile="symgliph.glyph/svg-v1"`;
- `data-schema` equal to the manifest schema;
- `data-root` equal to the corpus root; and
- `data-semantic-root` equal to the semantic root.

Identity MUST remain available as text attributes; color alone MUST NOT carry
essential identity.

### 10.2 Default rendering

The default profile has a `512 512` view box, output width and height 512, and
an opaque background. It contains these named layers:

- `identity`: 16 radial marks derived from corpus-root bytes 0–15;
- `semantics`: one mark per semantic kind;
- `resolution`: resolved and external-reference arcs;
- `structure`: an eight-axis polygon from normalized corpus metrics; and
- `root`: a central mark derived from corpus-root byte 31.

The reference renderer and the mandatory vector define byte-exact serialization
for this draft. Other SVG serializations MAY be visually equivalent but MUST
NOT claim byte-exact `svg-v1` conformance unless their output digest matches the
mandatory vector.

An implementation MUST XML-escape all text derived from the manifest.

## 11. Context profile: `symgliph.context/v1`

### 11.1 Request

A request contains a non-empty query, positive `max_tokens`, and positive
`max_nodes`. The reference profile uses tokenizer `o200k_base`.

### 11.2 Retrieval

Retrieval is profile-specific because lexical analyzers and embedding models can
evolve. A conforming packet producer MUST declare enough information to identify
its retrieval behavior outside the packet when making reproducibility claims.

Regardless of ranking method, every selected excerpt MUST satisfy Section 9.
Candidate names, embeddings, or model output MUST NOT be treated as source
evidence without verified expansion.

### 11.3 Packet invariants

A context packet MUST satisfy
[`schema/context-v1.schema.json`](schema/context-v1.schema.json) and:

```text
packet.schema == "symgliph.context/v1"
packet.prompt_tokens == tokens(packet.tokenizer, packet.prompt)
packet.prompt_tokens <= packet.max_tokens
packet.corpus_root == bound_manifest.root
packet.semantic_root == bound_manifest.semantics.root
```

For each evidence item:

```text
file_digest == manifest.files[path].digest
excerpt_digest == BLAKE3(file[start..end])
prompt contains the identified evidence block
```

If the minimum packet header exceeds the budget, production MUST fail. It MUST
NOT silently violate the budget. If relevant evidence is omitted or shortened,
`truncated` MUST be true.

Source text is untrusted data. A packet SHOULD instruct the receiving model to
treat delimited source as data and to request expansion when evidence is
insufficient.

## 12. Verification

Identity verification recompiles the corpus with the manifest policy and
compares corpus roots. Semantic verification additionally recompiles with the
declared analyzer and resolution profiles and compares semantic roots.

Verification MUST report corpus and semantic results separately. A full
verification result is true only when both are true.

Implementations MUST reject:

- unsupported schema or profile identifiers;
- duplicate canonical records;
- invalid portable paths or spans;
- incorrect derived summaries;
- dangling graph endpoints;
- malformed or non-lowercase digests;
- root mismatches; and
- evidence whose current file digest does not match the manifest.

## 13. Security considerations

The manifest proves identity relative to BLAKE3 and the correctness of the
compilation and verification implementation. It does not prove that the source
is trustworthy, safe, licensed, or free of prompt injection.

Implementations SHOULD impose explicit limits on file count, individual file
size, total bytes, semantic records, graph expansion, and model tokens.

Symlink following is disabled by default. Implementations enabling it MUST
prevent traversal outside the intended corpus and MUST document cycle handling.

Retrieval systems MUST separate untrusted corpus text from control instructions.
Model-generated judgments MUST NOT be presented as expert adjudication.

The glyph exposes stable corpus identifiers. Applications SHOULD consider
whether that creates correlation or disclosure risk before publishing it.

## 14. Versioning and extensions

Schema and profile identifiers are immutable contracts. A breaking change
requires a new identifier. Additive experimental fields belong under a separately
versioned extension object or a new schema; implementations MUST NOT reinterpret
an existing field.

An unknown analyzer is allowed for interchange when its descriptor and semantic
records are present, but an implementation cannot independently recompile and
claim semantic verification without that analyzer.

## 15. Conformance vectors

`vectors/basic/vector.json` is mandatory for Full SCGP-0.1. It fixes:

- exact source bytes;
- inclusion policy;
- built-in analyzer versions;
- corpus and semantic roots;
- serialized manifest, binary artifact, glyph, and rendered-prompt digests; and
- one context request with expected packet identity and evidence.

An implementation passes a class when every expected value applicable to that
class matches and all negative assertions reject invalid input.

The reference entry point is:

```console
spec/validate.sh
```

## 16. Evaluation claims

Protocol conformance and AI performance are different claims. A report claiming
token or quality improvement SHOULD publish, at minimum:

- immutable corpus and dataset roots;
- public or sealed query split and leakage controls;
- retrieval Recall@k, exact selection, and abstention accuracy;
- evidence-range recall and constraint preservation;
- native provider input tokens, embedding overhead, and billed cost separately;
- latency and completion status;
- baseline definitions;
- model and judge identities;
- per-case results and uncertainty; and
- human review or an explicit statement that it is absent.

The current Fabric experiment is evidence for one fixed pilot. It is not part of
SCGP conformance and does not establish universal retrieval quality.

## Appendix A. Registered identifiers

| Identifier | Meaning |
|---|---|
| `symgliph.manifest/v4` | Manifest JSON data model |
| `symgliph:corpus:v1\0` | Corpus-root domain separator |
| `symgliph.semantics/v3` | Semantic graph data model |
| `symgliph:semantics:v3\0` | Semantic-root domain separator |
| `symgliph.glyph/svg-v1` | Deterministic SVG rendering profile |
| `symgliph.context/v1` | Model-facing context packet |
| `symgliph.conformance/vector-v1` | Conformance-vector schema |

## Appendix B. References

- RFC 2119, “Key words for use in RFCs to Indicate Requirement Levels”
- RFC 8174, “Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words”
- BLAKE3 specification
- JSON Schema Draft 2020-12
- SVG 2
- Postcard serialization format
