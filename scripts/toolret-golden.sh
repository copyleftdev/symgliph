#!/usr/bin/env bash
set -euo pipefail

query_revision="6d7b85937b47a11cdd0dfe374c42f57236407124"
tool_revision="e06c38c75612b6536bd959e08cdd345894aba6a7"
cache_root="${SYMGLIPH_TOOLRET_CACHE:-.symglyph/toolret}"
output_root="${SYMGLIPH_TOOLRET_OUTPUT:-.symglyph/golden/toolret-candidate}"
queries_root="$cache_root/queries-$query_revision"
tools_root="$cache_root/tools-$tool_revision"

mkdir -p "$queries_root" "$tools_root"

hf download hugFu/ToolRet-Queries \
  --repo-type dataset \
  --revision "$query_revision" \
  --include '*.parquet' \
  --include README.md \
  --local-dir "$queries_root"

hf download mangopy/ToolRet-Tools \
  --repo-type dataset \
  --revision "$tool_revision" \
  --include '*.parquet' \
  --include README.md \
  --local-dir "$tools_root"

cargo run --quiet --features golden --bin symgliph-golden -- \
  import-toolret \
  --queries-root "$queries_root" \
  --tools-root "$tools_root" \
  --query-revision "$query_revision" \
  --tool-revision "$tool_revision" \
  --output "$output_root"

cargo run --quiet --features golden --bin symgliph-golden -- \
  validate "$output_root"
