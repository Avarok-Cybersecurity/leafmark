#!/usr/bin/env bash
# Builds the npm package into crates/leafmark-wasm/pkg/: wasm32-unknown-unknown (never WASI),
# bound for Node.js (node/, used by the tests), bundlers (bundler/) and plain browsers (web/).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$here/pkg"
cd "$root"

workspace_version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
package_version="$(node -p "require('$here/package.json').version")"
if [ "$workspace_version" != "$package_version" ]; then
  echo "package.json version $package_version differs from the workspace version $workspace_version" >&2
  exit 1
fi

bindgen_crate="$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"/\1/p;}' Cargo.lock)"
if ! command -v wasm-bindgen >/dev/null; then
  echo "wasm-bindgen CLI not found: cargo install wasm-bindgen-cli --version $bindgen_crate --locked" >&2
  exit 1
fi
bindgen_cli="$(wasm-bindgen --version | awk '{print $2}')"
if [ "$bindgen_cli" != "$bindgen_crate" ]; then
  echo "wasm-bindgen CLI $bindgen_cli does not match the crate $bindgen_crate" >&2
  exit 1
fi

cargo build -p leafmark-wasm --target wasm32-unknown-unknown --profile wasm-release
input="$root/target/wasm32-unknown-unknown/wasm-release/leafmark_wasm.wasm"

rm -rf "$out"
for pair in nodejs:node bundler:bundler web:web; do
  target="${pair%%:*}"
  dir="$out/${pair##*:}"
  wasm-bindgen --target "$target" --out-dir "$dir" --out-name leafmark "$input"
  if command -v wasm-opt >/dev/null; then
    wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
      --enable-mutable-globals "$dir/leafmark_bg.wasm" -o "$dir/leafmark_bg.wasm"
  fi
done
cp "$here/package.json" "$root/README.md" "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$root/NOTICE" "$out/"

size="$(wc -c < "$out/node/leafmark_bg.wasm" | tr -d ' ')"
gz="$(gzip -9 -c "$out/node/leafmark_bg.wasm" | wc -c | tr -d ' ')"
echo "built $out (leafmark_bg.wasm: $size bytes, $gz gzipped)"
