#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"
cd "$ROOT"

run() {
  echo
  echo ">>> $*"
  "$@"
}

have() {
  command -v "$1" >/dev/null 2>&1
}

has_package_script() {
  local script_name="$1"
  if [[ ! -f package.json ]]; then
    return 1
  fi
  if ! have node; then
    return 1
  fi
  node -e 'const fs=require("fs"); const pkg=JSON.parse(fs.readFileSync("package.json","utf8")); process.exit(pkg.scripts && pkg.scripts[process.argv[1]] ? 0 : 1)' "$script_name"
}

rust_checked=false
js_checked=false

if [[ -f Cargo.toml ]]; then
  rust_checked=true
  if have cargo; then
    run cargo fmt --all --check
    run cargo clippy --workspace --all-targets --all-features -- -D warnings
    run cargo test --workspace --all-features
  else
    echo "cargo not found; Rust checks skipped" >&2
  fi
fi

if [[ -f pnpm-workspace.yaml || -f package.json ]]; then
  js_checked=true
  if have pnpm; then
    if has_package_script lint; then
      run pnpm lint
    else
      echo "pnpm lint not defined; skipped"
    fi

    if has_package_script typecheck; then
      run pnpm typecheck
    else
      echo "pnpm typecheck not defined; skipped"
    fi

    if has_package_script test; then
      run pnpm test
    else
      echo "pnpm test not defined; skipped"
    fi
  else
    echo "pnpm not found; JS/TS checks skipped" >&2
  fi
fi

if [[ "$rust_checked" == false && "$js_checked" == false ]]; then
  echo "No Cargo.toml, package.json, or pnpm-workspace.yaml found. Nothing to verify." >&2
fi
