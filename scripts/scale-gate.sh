#!/usr/bin/env bash
set -euo pipefail

lines="${SYMGLIPH_SCALE_LINES:-1000000}"
files="${SYMGLIPH_SCALE_FILES:-100}"
max_build_ms="${SYMGLIPH_MAX_BUILD_MS:-120000}"
max_peak_kib="${SYMGLIPH_MAX_PEAK_KIB:-2097152}"
max_binary_bytes="${SYMGLIPH_MAX_BINARY_BYTES:-419430400}"
max_query_ns="${SYMGLIPH_MAX_QUERY_NS:-10000}"
min_lines_per_second="${SYMGLIPH_MIN_LINES_PER_SECOND:-10000}"

report_file="$(mktemp)"
rss_file="$(mktemp)"
trap 'rm -f "$report_file" "$rss_file"' EXIT

cargo build --release --bin symgliph-scale
/usr/bin/time -f '%M' -o "$rss_file" \
  target/release/symgliph-scale --lines "$lines" --files "$files" >"$report_file"

peak_kib="$(tr -d '[:space:]' <"$rss_file")"
build_ms="$(jq -r '.build_ms' "$report_file")"
binary_bytes="$(jq -r '.binary_bytes' "$report_file")"
name_query_ns="$(jq -r '.name_query_mean_ns' "$report_file")"
id_query_ns="$(jq -r '.id_query_mean_ns' "$report_file")"
corpus_lines="$(jq -r '.corpus_lines' "$report_file")"
references="$(jq -r '.semantic_references' "$report_file")"
resolved="$(jq -r '.resolved_references' "$report_file")"
unresolved="$(jq -r '.unresolved_references' "$report_file")"
throughput="$(jq -r '.lines_per_second' "$report_file")"

if (( corpus_lines != lines )); then
  echo "scale gate failed: expected ${lines} lines, counted ${corpus_lines}" >&2
  exit 1
fi
if (( resolved != references || unresolved != 0 )); then
  echo "scale gate failed: ${resolved}/${references} resolved, ${unresolved} unresolved" >&2
  exit 1
fi

if (( build_ms > max_build_ms )); then
  echo "scale gate failed: build ${build_ms}ms > ${max_build_ms}ms" >&2
  exit 1
fi
if (( peak_kib > max_peak_kib )); then
  echo "scale gate failed: peak ${peak_kib}KiB > ${max_peak_kib}KiB" >&2
  exit 1
fi
if (( binary_bytes > max_binary_bytes )); then
  echo "scale gate failed: binary ${binary_bytes}B > ${max_binary_bytes}B" >&2
  exit 1
fi
if (( name_query_ns > max_query_ns || id_query_ns > max_query_ns )); then
  echo "scale gate failed: query latency exceeded ${max_query_ns}ns" >&2
  exit 1
fi
if (( throughput < min_lines_per_second )); then
  echo "scale gate failed: throughput ${throughput} < ${min_lines_per_second} lines/s" >&2
  exit 1
fi

jq --argjson peak_kib "$peak_kib" '. + {peak_kib: $peak_kib}' "$report_file"
