# Symgliph specification package

This directory is the implementation-independent contract for Symgliph 0.1.

- [`symgliph-context-glyph-v0.1.md`](symgliph-context-glyph-v0.1.md) is the
  normative draft specification.
- [`eceb-v0.1.md`](eceb-v0.1.md) defines the quality-constrained Enterprise
  Context Efficiency Benchmark.
- [`adaptive-context-v0.2.md`](adaptive-context-v0.2.md) defines the experimental
  deterministic expansion and evidence-sufficiency profile.
- [`schema/`](schema/) contains JSON Schema 2020-12 definitions for interchange
  artifacts and conformance vectors.
- [`vectors/basic/`](vectors/basic/) is the mandatory deterministic test vector.
- [`validate.sh`](validate.sh) is the conformance entry point for this reference
  implementation.

ECEB has an independent gate because benchmark validity and SCGP protocol
conformance are different claims:

```console
scripts/eceb-conformance.sh
```

The non-normative comparative study profile has separate suite, run, and report
schemas under [`schema/`](schema/) and two public 30-task replay gates:

```console
scripts/eceb-study-check.sh
scripts/eceb-adaptive-study-check.sh
```

See [`docs/eceb-multiswe-study.md`](../docs/eceb-multiswe-study.md) for the
original methodology and
[`docs/eceb-adaptive-study.md`](../docs/eceb-adaptive-study.md) for the adaptive
follow-up. These artifacts extend ECEB measurement; they do not change the
normative ECEB-0.1 protocol.

Run the complete local conformance gate from the repository root:

```console
spec/validate.sh
```

The specification distinguishes protocol conformance from experimental model
quality. A conforming implementation can produce and verify the same artifacts;
quality claims require a separately declared evaluation profile and dataset.
