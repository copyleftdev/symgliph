#!/usr/bin/env bash
set -euo pipefail

spec_root="$(cd "$(dirname "$0")" && pwd)"
project_root="$(cd "$spec_root/.." && pwd)"
vector_root="$spec_root/vectors/basic"
work_dir="$(mktemp -d /tmp/symgliph-conformance.XXXXXX)"
artifact_dir="$work_dir/artifact"
packet_path="$work_dir/context.json"
adaptive_path="$work_dir/adaptive-context.json"

cleanup() {
  rm -rf -- "$work_dir"
}
trap cleanup EXIT

cd "$project_root"

for document in "$spec_root"/schema/*.json "$vector_root/vector.json"; do
  jq empty "$document" >/dev/null
done

if command -v check-jsonschema >/dev/null 2>&1; then
  schema_validate() {
    check-jsonschema --schemafile "$1" "$2"
  }
elif command -v jsonschema >/dev/null 2>&1; then
  schema_validate() {
    PYTHONWARNINGS=ignore::DeprecationWarning jsonschema -i "$2" "$1"
  }
else
  echo "error: install check-jsonschema or jsonschema for schema validation" >&2
  exit 1
fi

schema_validate \
  "$spec_root/schema/conformance-vector-v1.schema.json" \
  "$vector_root/vector.json"

cargo run --quiet -- build "$vector_root/corpus" --output "$artifact_dir" >/dev/null
cargo run --quiet -- pack "$vector_root/corpus" \
  --manifest "$artifact_dir/manifest.symglyph" \
  --query "How is a source digest verified before expansion?" \
  --max-tokens 800 \
  --max-nodes 4 >"$packet_path"
cargo run --quiet -- adaptive-pack "$vector_root/corpus" \
  --manifest "$artifact_dir/manifest.symglyph" \
  --query "How is a source digest verified before expansion?" \
  --min-tokens 400 \
  --max-tokens 800 \
  --token-step 200 \
  --min-nodes 1 \
  --max-nodes 4 \
  --node-step 1 \
  --min-query-term-coverage-bps 5000 \
  --min-evidence 1 >"$adaptive_path"

schema_validate "$spec_root/schema/manifest-v4.schema.json" "$artifact_dir/manifest.json"
schema_validate "$spec_root/schema/context-v1.schema.json" "$packet_path"
schema_validate "$spec_root/schema/adaptive-context-v1.schema.json" "$adaptive_path"

if cargo run --quiet -- adaptive-pack "$vector_root/corpus" \
  --manifest "$artifact_dir/manifest.symglyph" \
  --query "nonexistent quantum allocator" \
  --min-tokens 400 \
  --max-tokens 400 \
  --min-nodes 1 \
  --max-nodes 1 \
  --min-evidence 1 \
  --require-sufficient >/dev/null 2>"$work_dir/adaptive-negative.stderr"; then
  echo "error: adaptive fail-closed mode accepted insufficient evidence" >&2
  exit 1
fi
rg --fixed-strings "adaptive context estimate failed" \
  "$work_dir/adaptive-negative.stderr" >/dev/null

rg --fixed-strings 'data-glyph-profile="symgliph.glyph/svg-v1"' "$artifact_dir/glyph.svg" >/dev/null
rg --fixed-strings "data-root=\"$(jq -r .expected.corpus_root "$vector_root/vector.json")\"" \
  "$artifact_dir/glyph.svg" >/dev/null

cargo test --quiet --test spec_conformance

echo "SCGP-0.1 full conformance: PASS"
