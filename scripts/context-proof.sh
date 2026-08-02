#!/usr/bin/env bash
set -euo pipefail

corpus_root="${1:-.}"
query="${2:-How does CorpusBuilder build and verify the semantic graph?}"
max_tokens="${SYMGLIPH_CONTEXT_MAX_TOKENS:-4000}"
max_nodes="${SYMGLIPH_CONTEXT_MAX_NODES:-12}"
max_ratio_bps="${SYMGLIPH_CONTEXT_MAX_RATIO_BPS:-2500}"

cargo run --quiet -- build "$corpus_root" >/dev/null
cargo run --quiet -- prove-context "$corpus_root" \
  --query "$query" \
  --max-tokens "$max_tokens" \
  --max-nodes "$max_nodes" \
  --max-ratio-bps "$max_ratio_bps"
