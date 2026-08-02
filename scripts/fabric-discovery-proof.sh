#!/usr/bin/env bash
set -euo pipefail

export SYMGLIPH_FABRIC_SUITE=fabric-discovery
exec "$(dirname "$0")/fabric-proof.sh" "$@"
