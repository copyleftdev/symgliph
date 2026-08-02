# ECEB enterprise seed v0.1

This directory is the mandatory **conformance seed** for the Enterprise Context
Efficiency Benchmark 0.1. It mixes five synthetic enterprise source types:

- Rust authentication code;
- an architecture RFC;
- an operations runbook;
- pull-request history; and
- a restricted payroll distractor.

The two tasks require evidence across code, design history, and operations while
explicitly denying the semantically similar payroll artifact. Every source is
synthetic and safe to publish.

## What the fixture proves

The fixture proves that an implementation can:

- verify complete corpus bytes before evaluation;
- derive and check the ECEB corpus root;
- compare full permitted context with a budget ladder;
- enforce a quality non-inferiority margin;
- require exact evidence provenance;
- reject restricted-source leakage;
- reject stale evidence and token overflow;
- require repeatable context construction; and
- emit a schema-valid metric vector.

The checked-in run uses deterministic fixture answers, synthetic costs, and
declared conformance-only quality scores. Its 86.51% mean token reduction and
79.40% mean cost reduction are **not empirical model results**.

## Run the gate

From the repository root:

```console
scripts/eceb-conformance.sh
```

Or evaluate the passing run directly:

```console
cargo run -- evaluate-eceb \
  datasets/eceb-v0.1/benchmark.json \
  datasets/eceb-v0.1/runs/conformance-pass.json \
  --corpus datasets/eceb-v0.1/corpus
```

The normative contract is [`spec/eceb-v0.1.md`](../../spec/eceb-v0.1.md).

## Replacing the fixture with a real run

Keep `benchmark_id` and `corpus_root` immutable. Replace the model, judge,
pricing snapshot, answers, evidence selections, context digests, and raw metrics
with measurements from the declared provider. Record at least two repetitions
for every baseline and budget under evaluation. Do not publish a quality claim
without the judge rubric and raw judgments required by the specification.
