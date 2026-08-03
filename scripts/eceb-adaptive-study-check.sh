#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
suite="$repo_root/benchmarks/eceb-multiswe-rust-v0.1.json"
results="$repo_root/benchmarks/results/eceb-multiswe-rust-adaptive-v0.2"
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
  "$results/symgliph_compiled.json"
  "$results/symgliph_adaptive.json"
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
  (.strategies[] | select(.strategy == "symgliph_adaptive") |
    .token_savings.mean_bps == 9780 and
    .evidence_recall.mean_bps == 5185 and
    .mean_localization_recall_bps == 4509 and
    .mean_localization_precision_bps == 7444 and
    .total_localization_cost_microusd == 57316)
' "$results/report.json" >/dev/null

jq -e '
  (.observations | length) == 30 and
  all(.observations[];
    .adaptive_trace != null and
    .adaptive_trace.selected_round == (.adaptive_trace.rounds | length) and
    .prompt_tokens == .adaptive_trace.rounds[-1].prompt_tokens and
    .context_blake3 == .adaptive_trace.rounds[-1].context_blake3 and
    .selected_paths == .adaptive_trace.rounds[-1].selected_paths) and
  ([.observations[] | select(.adaptive_trace.stop_reason == "estimated_sufficient")] | length) == 12 and
  ([.observations[] | select(.adaptive_trace.stop_reason == "hard_limit_reached")] | length) == 18
' "$results/symgliph_adaptive.json" >/dev/null

jq '.observations[0].adaptive_trace.selected_round += 1' \
  "$results/symgliph_adaptive.json" >"$temporary/invalid-adaptive.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --features openrouter \
  --bin symgliph-eceb-study -- evaluate "$suite" \
  "$results/full_context.json" "$temporary/invalid-adaptive.json" \
  --output "$temporary/invalid-report.json" 2>"$temporary/invalid.stderr"; then
  echo "error: adaptive study evaluator accepted a mismatched selected round" >&2
  exit 1
fi
rg -q 'selected round .* does not equal final round' "$temporary/invalid.stderr"

jq '
  (.observations | map(.adaptive_trace.stop_reason == "hard_limit_reached") | index(true)) as $index |
  (.observations[$index].adaptive_trace.rounds[0]) as $round |
  .observations[$index].adaptive_trace.rounds = [$round] |
  .observations[$index].adaptive_trace.selected_round = 1 |
  .observations[$index].prompt_tokens = $round.prompt_tokens |
  .observations[$index].context_blake3 = $round.context_blake3 |
  .observations[$index].selected_paths = $round.selected_paths
' "$results/symgliph_adaptive.json" >"$temporary/early-hard-limit.json"
if cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --features openrouter \
  --bin symgliph-eceb-study -- evaluate "$suite" \
  "$results/full_context.json" "$temporary/early-hard-limit.json" \
  --output "$temporary/early-hard-limit-report.json" \
  2>"$temporary/early-hard-limit.stderr"; then
  echo "error: adaptive study evaluator accepted an early hard-limit claim" >&2
  exit 1
fi
rg -q 'before reaching both configured maxima' "$temporary/early-hard-limit.stderr"

echo "ECEB adaptive Multi-SWE-bench study: PASS"
