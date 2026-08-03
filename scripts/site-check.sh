#!/usr/bin/env bash
set -euo pipefail

site_root="${1:-site}"

for required in index.html styles.css app.js glyph-mark.svg 404.html robots.txt sitemap.xml; do
  test -s "$site_root/$required" || {
    echo "error: missing or empty $site_root/$required" >&2
    exit 1
  }
done

node --check "$site_root/app.js"

for anchor in main-content mechanism evidence protocol; do
  rg --fixed-strings "id=\"$anchor\"" "$site_root/index.html" >/dev/null || {
    echo "error: missing #$anchor anchor" >&2
    exit 1
  }
done

for target in \
  "https://github.com/copyleftdev/symgliph" \
  "spec/symgliph-context-glyph-v0.1.md" \
  "spec/ECEB-0.1.md" \
  "spec/SACP-0.2.md" \
  "https://github.com/copyleftdev/symgliph/blob/main/docs/eceb-adaptive-study.md"; do
  rg --fixed-strings "$target" "$site_root/index.html" >/dev/null || {
    echo "error: missing public target $target" >&2
    exit 1
  }
done

rg --fixed-strings 'href="#main-content"' "$site_root/index.html" >/dev/null
rg --fixed-strings 'prefers-reduced-motion: reduce' "$site_root/styles.css" >/dev/null
rg --fixed-strings ':focus-visible' "$site_root/styles.css" >/dev/null
rg --fixed-strings 'viewport-fit=cover' "$site_root/index.html" >/dev/null
rg --fixed-strings 'https://symgliph.org/' "$site_root/index.html" >/dev/null
rg --fixed-strings 'data-hero-replay' "$site_root/index.html" >/dev/null
rg --fixed-strings 'Source-verifiable' "$site_root/index.html" >/dev/null
rg --fixed-strings 'Context and Glyph are sibling profiles' "$site_root/index.html" >/dev/null

for rejected_claim in \
  "Keep the truth" \
  "the exact context an AI needs" \
  "only the evidence a question needs" \
  "turn an arbitrary corpus"; do
  if rg --fixed-strings "$rejected_claim" "$site_root/index.html"; then
    echo "error: unsupported public claim: $rejected_claim" >&2
    exit 1
  fi
done

if rg -n 'background-clip[[:space:]]*:[[:space:]]*text|-webkit-background-clip[[:space:]]*:[[:space:]]*text' "$site_root/styles.css"; then
  echo "error: gradient text is forbidden by the design contract" >&2
  exit 1
fi

if rg -n 'border-(left|right)[[:space:]]*:[[:space:]]*[2-9][0-9]*px' "$site_root/styles.css"; then
  echo "error: thick side-stripe borders are forbidden by the design contract" >&2
  exit 1
fi

if rg -n 'href="#[[:space:]]*"|outline[[:space:]]*:[[:space:]]*none' "$site_root"; then
  echo "error: empty links and removed focus outlines are not allowed" >&2
  exit 1
fi

echo "static site contract: PASS"
