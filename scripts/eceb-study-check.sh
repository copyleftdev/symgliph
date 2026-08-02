#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
suite="$repo_root/benchmarks/eceb-multiswe-rust-v0.1.json"
results="$repo_root/benchmarks/results/eceb-multiswe-rust-v0.1"
temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT

if command -v check-jsonschema >/dev/null 2>&1; then
  schema_validate() {
    check-jsonschema --schemafile "$1" "${@:2}"
  }
elif command -v jsonschema >/dev/null 2>&1; then
  schema_validate() {
    local schema="$1"
    shift
    local arguments=()
    for instance in "$@"; do
      arguments+=(--instance "$instance")
    done
    PYTHONWARNINGS=ignore::DeprecationWarning jsonschema "${arguments[@]}" "$schema"
  }
else
  echo "error: install check-jsonschema or jsonschema for study validation" >&2
  exit 1
fi

runs=(
  "$results/full_context.json"
  "$results/lexical_bm25.json"
  "$results/embedding_cosine.json"
  "$results/symgliph_compiled.json"
)

schema_validate "$repo_root/spec/schema/eceb-study-suite-v0.1.schema.json" "$suite"
schema_validate "$repo_root/spec/schema/eceb-study-run-v0.1.schema.json" "${runs[@]}"
schema_validate "$repo_root/spec/schema/eceb-study-report-v0.1.schema.json" "$results/report.json"

cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --features openrouter \
  --bin symgliph-eceb-study -- evaluate "$suite" "${runs[@]}" \
  --output "$temporary/report.json"
cmp "$results/report.json" "$temporary/report.json"

jq -e '
  .passed == true and
  (.strategies | length) == 4 and
  all(.strategies[]; .qualified_tasks == 30 and .total_tasks == 30 and (.failures | length) == 0) and
  (.strategies[] | select(.strategy == "symgliph_compiled") |
    .token_savings.mean_bps == 9758 and
    .evidence_recall.mean_bps == 5185 and
    .mean_localization_recall_bps == 4176 and
    .total_localization_cost_microusd == 66826)
' "$results/report.json" >/dev/null

jq '.observations = .observations[:-1]' \
  "$results/lexical_bm25.json" > "$temporary/incomplete.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --features openrouter \
  --bin symgliph-eceb-study -- evaluate "$suite" \
  "$results/full_context.json" "$temporary/incomplete.json" \
  "$results/embedding_cosine.json" "$results/symgliph_compiled.json" \
  --output "$temporary/invalid-report.json" 2>"$temporary/invalid.stderr"; then
  echo "error: study evaluator accepted a missing paired observation" >&2
  exit 1
fi
rg -q 'requires 1 repetitions, found 0' "$temporary/invalid.stderr"

echo "ECEB Multi-SWE-bench Rust study: PASS"
