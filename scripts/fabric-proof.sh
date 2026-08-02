#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "usage: $0 <fabric-repository> <openrouter-env-file>" >&2
  exit 64
fi

fabric_root="$1"
env_file="$2"
subset_size="${SYMGLIPH_FABRIC_SUBSET_SIZE:-24}"
question_count="${SYMGLIPH_FABRIC_QUESTION_COUNT:-6}"
suite="${SYMGLIPH_FABRIC_SUITE:-fabric}"
discovery_spec="${SYMGLIPH_FABRIC_DISCOVERY_SPEC:-benchmarks/fabric-discovery.json}"
pattern_root="$fabric_root/data/patterns"
fabric_commit="$(git -C "$fabric_root" rev-parse HEAD)"
subset_root=".symglyph/fabric-subsets/${fabric_commit}-${subset_size}"
selection_file="$subset_root/selection.tsv"
report_file=".symglyph/${suite}-openrouter-proof-${fabric_commit:0:12}.json"

mkdir -p "$subset_root"
find "$pattern_root" -mindepth 2 -maxdepth 2 -type f -name system.md -print0 |
  while IFS= read -r -d '' source; do
    pattern="$(basename "$(dirname "$source")")"
    digest="$(printf '%s' "$pattern" | sha256sum | cut -d' ' -f1)"
    printf '%s\t%s\n' "$digest" "$pattern"
  done |
  sort -k1,1 |
  head -n "$subset_size" >"$selection_file"

while IFS=$'\t' read -r _ pattern; do
  mkdir -p "$subset_root/$pattern"
  cp "$pattern_root/$pattern/system.md" "$subset_root/$pattern/system.md"
done <"$selection_file"

printf 'fabric_commit\t%s\nsubset_size\t%s\n' "$fabric_commit" "$subset_size" >"$subset_root/provenance.tsv"

cargo run --quiet -- build "$subset_root"
cargo run --quiet --features openrouter --bin symgliph-openrouter-proof -- \
  "$subset_root" \
  --suite "$suite" \
  --question-count "$question_count" \
  --discovery-spec "$discovery_spec" \
  --env-file "$env_file" \
  --output "$report_file"
