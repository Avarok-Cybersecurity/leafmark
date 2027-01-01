#!/usr/bin/env bash
# CI guards: every tracked source file is at most 250 lines, every crate forbids unsafe code, and
# every manifest carries the workspace version.
set -euo pipefail
limit=250
offenders=0
while IFS= read -r file; do
  lines=$(wc -l < "$file" | tr -d '[:space:]')
  if [ "$lines" -gt "$limit" ]; then
    echo "::error file=${file}::${file} has ${lines} lines (limit ${limit})"
    offenders=$((offenders + 1))
  fi
done < <(git ls-files '*.rs' '*.mjs' '*.sh' '*.yml' '*.md' ':!:CHANGELOG.md')
for lib in $(git ls-files 'crates/*/src/lib.rs'); do
  grep -q '^#!\[forbid(unsafe_code)\]' "$lib" || { echo "::error file=${lib}::missing #![forbid(unsafe_code)]"; offenders=$((offenders + 1)); }
done
if git grep -n -w 'unsafe' -- 'crates/*.rs' | grep -v 'forbid(unsafe_code)\|unsafe_code = "forbid"'; then
  echo "::error::the word unsafe appears in crate sources"; offenders=$((offenders + 1))
fi
# One version: the workspace's. pyproject.toml and the npm manifest must repeat it exactly.
want=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p;}' Cargo.toml)
py=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' pyproject.toml | head -n 1)
npm=$(sed -n 's/^  "version": "\([^"]*\)".*/\1/p' crates/leafmark-wasm/package.json)
for pair in "pyproject.toml:$py" "crates/leafmark-wasm/package.json:$npm"; do
  [ "${pair#*:}" = "$want" ] || { echo "::error file=${pair%%:*}::version ${pair#*:} is not the workspace version ${want}"; offenders=$((offenders + 1)); }
done
bash scripts/check-pins.sh || offenders=$((offenders + 1))
[ "$offenders" -eq 0 ] || { echo "${offenders} guard failure(s)"; exit 1; }
echo "guards: all clear"
