# Symgliph specification package

This directory is the implementation-independent contract for Symgliph 0.1.

- [`symgliph-context-glyph-v0.1.md`](symgliph-context-glyph-v0.1.md) is the
  normative draft specification.
- [`schema/`](schema/) contains JSON Schema 2020-12 definitions for interchange
  artifacts and conformance vectors.
- [`vectors/basic/`](vectors/basic/) is the mandatory deterministic test vector.
- [`validate.sh`](validate.sh) is the conformance entry point for this reference
  implementation.

Run the complete local conformance gate from the repository root:

```console
spec/validate.sh
```

The specification distinguishes protocol conformance from experimental model
quality. A conforming implementation can produce and verify the same artifacts;
quality claims require a separately declared evaluation profile and dataset.
