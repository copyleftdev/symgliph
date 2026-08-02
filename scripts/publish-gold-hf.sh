#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <hugging-face-dataset-id>" >&2
  echo "example: $0 codetestcode/semantic-routing-gold" >&2
  exit 64
fi

repo_id="$1"
dataset_root="datasets/semantic-routing-gold"
manifest="$dataset_root/manifest.json"
expected_root="ecb156cfec7ce8c60eb1fda1819b7f9480be392ca58f1160d800a6493d5afe3f"

cargo run --quiet --features golden --bin symgliph-golden -- \
  validate "$dataset_root"

test "$(jq -r '.schema' "$manifest")" = "symgliph.semantic-routing-gold/v1"
test "$(jq -r '.dataset_root' "$manifest")" = "$expected_root"
test "$(jq -r '.collection_tier' "$manifest")" = "gold"
test "$(jq -r '.publish_ready' "$manifest")" = "true"

hf auth whoami
hf repo create "$repo_id" --repo-type dataset --exist-ok
hf upload "$repo_id" "$dataset_root" . \
  --repo-type dataset \
  --commit-message "Publish Symgliph semantic routing gold Fabric seed" \
  --commit-description "Gold collection root $expected_root; structurally valid and publish-ready. Expert adjudication remains explicitly incomplete."

echo "published https://huggingface.co/datasets/$repo_id"
