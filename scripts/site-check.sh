#!/usr/bin/env bash
set -euo pipefail

site_root="${1:-site}"

for required in index.html styles.css app.js glyph-mark.svg 404.html robots.txt sitemap.xml CNAME; do
  test -s "$site_root/$required" || {
    echo "error: missing or empty $site_root/$required" >&2
    exit 1
  }
done

test "$(tr -d '\r\n' < "$site_root/CNAME")" = "symgliph.org" || {
  echo "error: CNAME must contain symgliph.org" >&2
  exit 1
}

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
  "https://huggingface.co/datasets/codetestcode/semantic-routing-gold"; do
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
