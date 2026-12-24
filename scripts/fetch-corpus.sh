#!/usr/bin/env bash
# Fetch the fixed benchmark corpus (bench/corpus.tsv) into corpus/. Never committed.
# Each file is checked against bench/corpus.sha256 when that file lists it.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
dest="${1:-$root/corpus}"
mkdir -p "$dest"
grep -v '^#' "$root/bench/corpus.tsv" | while IFS=$'\t' read -r id _class url; do
  out="$dest/$id.pdf"
  [ -s "$out" ] || curl -fsSL --retry 2 -A 'Mozilla/5.0 (corpus fetch)' -o "$out" "$url"
done
if [ -f "$root/bench/corpus.sha256" ]; then (cd "$dest" && shasum -a 256 -c "$root/bench/corpus.sha256"); fi
