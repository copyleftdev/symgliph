#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture="$repo_root/datasets/eceb-v0.1"
benchmark="$fixture/benchmark.json"
run="$fixture/runs/conformance-pass.json"
corpus="$fixture/corpus"
temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT

if command -v check-jsonschema >/dev/null 2>&1; then
  schema_validate() {
    check-jsonschema --schemafile "$1" "$2"
  }
elif command -v jsonschema >/dev/null 2>&1; then
  schema_validate() {
    PYTHONWARNINGS=ignore::DeprecationWarning jsonschema -i "$2" "$1"
  }
else
  echo "error: install check-jsonschema or jsonschema for ECEB validation" >&2
  exit 1
fi

schema_validate "$repo_root/spec/schema/eceb-benchmark-v0.1.schema.json" "$benchmark"
schema_validate "$repo_root/spec/schema/eceb-run-v0.1.schema.json" "$run"

cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -- \
  evaluate-eceb "$benchmark" "$run" --corpus "$corpus" \
  --output "$temporary/report.json"
schema_validate \
  "$repo_root/spec/schema/eceb-report-v0.1.schema.json" \
  "$temporary/report.json"
jq -e -s '.[0] == .[1]' \
  "$fixture/expected-report.json" "$temporary/report.json" >/dev/null
jq -e '
  .passed == true and
  .qualified_tasks == .total_tasks and
  .mean_token_savings_bps == 8651 and
  .mean_cost_savings_bps == 7940 and
  all(.tasks[]; .provenance_coverage_bps == 10000 and .policy_violations == 0 and .repeatable)
' "$temporary/report.json" >/dev/null

jq '
  (.observations[] |
    select(.task_id == "auth:bounded-retries" and .strategy == "compiled") |
    .selected_evidence) += [{
      "artifact_id": "hr:payroll-token-rotation",
      "source_blake3": "fa2010a2fae489777b5ae23131c431c79f681a773af04990d13fb44adaaa5d3a"
    }]
' "$run" > "$temporary/policy-leak.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -- \
  evaluate-eceb "$benchmark" "$temporary/policy-leak.json" --corpus "$corpus" \
  --output "$temporary/policy-report.json" 2>"$temporary/policy.stderr"; then
  echo "error: ECEB accepted restricted-source leakage" >&2
  exit 1
fi
jq -e '
  .passed == false and
  any(.tasks[]; .task_id == "auth:bounded-retries" and .policy_violations > 0)
' "$temporary/policy-report.json" >/dev/null

jq '
  (.observations[] |
    select(.task_id == "auth:bounded-retries" and .strategy == "compiled") |
    .selected_evidence[] |
    select(.artifact_id == "code:auth-verifier") |
    .source_blake3) = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
' "$run" > "$temporary/stale-evidence.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -- \
  evaluate-eceb "$benchmark" "$temporary/stale-evidence.json" --corpus "$corpus" \
  --output "$temporary/stale-report.json" 2>"$temporary/stale.stderr"; then
  echo "error: ECEB accepted stale selected evidence" >&2
  exit 1
fi
jq -e 'any(.tasks[].failures[]; contains("stale evidence"))' \
  "$temporary/stale-report.json" >/dev/null

jq '
  (.observations[] |
    select(.task_id == "auth:issuer-key-compromise" and .strategy == "compiled") |
    .prompt_tokens) = 513
' "$run" > "$temporary/token-overflow.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -- \
  evaluate-eceb "$benchmark" "$temporary/token-overflow.json" --corpus "$corpus" \
  --output "$temporary/token-report.json" 2>"$temporary/token.stderr"; then
  echo "error: ECEB accepted token-budget overflow" >&2
  exit 1
fi
jq -e 'any(.tasks[].failures[]; contains("exceeded token budget"))' \
  "$temporary/token-report.json" >/dev/null

jq '
  (.observations[] |
    select(
      .task_id == "auth:issuer-key-compromise" and
      .strategy == "compiled" and
      .repetition == 2
    ) |
    .context_blake3) = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
' "$run" > "$temporary/nondeterministic.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -- \
  evaluate-eceb "$benchmark" "$temporary/nondeterministic.json" --corpus "$corpus" \
  --output "$temporary/nondeterministic-report.json" 2>"$temporary/nondeterministic.stderr"; then
  echo "error: ECEB accepted nondeterministic context" >&2
  exit 1
fi
jq -e 'any(.tasks[].failures[]; contains("context digest changed"))' \
  "$temporary/nondeterministic-report.json" >/dev/null

echo "ECEB-0.1 conformance seed: PASS"
