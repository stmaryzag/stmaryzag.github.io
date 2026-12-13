#!/usr/bin/env bash
# build.sh — RUST_REBUILD_PLAN §1.4: fmt-check (non-mutating) → clippy (host+wasm)
# → tests → trunk build --release → cargo build --release -p stmary-server.
# Later-stage crates are skipped with a labeled SKIP (they do not exist yet).
set -uo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

FAIL=0
step() { printf '\n\033[1;36m== %s ==\033[0m\n' "$1"; }
ok()   { printf '\033[1;32mPASS\033[0m %s\n' "$1"; }
bad()  { printf '\033[1;31mFAIL\033[0m %s\n' "$1"; FAIL=1; }
skip() { printf '\033[1;33mSKIP\033[0m %s\n' "$1"; }

step "cargo fmt --all -- --check"
if cargo fmt --all -- --check; then ok "fmt"; else bad "fmt"; fi

step "cargo clippy --workspace --all-targets -- -D warnings (host)"
if cargo clippy --workspace --all-targets -- -D warnings; then ok "clippy host"; else bad "clippy host"; fi

step "cargo clippy -p stmary-web --all-targets --target wasm32-unknown-unknown -- -D warnings"
if [ -d crates/stmary-web ]; then
  if cargo clippy -p stmary-web --all-targets --target wasm32-unknown-unknown -- -D warnings; then
    ok "clippy wasm"
  else
    bad "clippy wasm"
  fi
else
  skip "clippy wasm (crates/stmary-web not created yet — stage B1)"
fi

step "cargo test --workspace"
if cargo test --workspace; then ok "tests"; else bad "tests"; fi

step "trunk build --release"
if [ -f crates/stmary-web/Trunk.toml ]; then
  if command -v trunk >/dev/null 2>&1; then
    if (cd crates/stmary-web && trunk build --release); then ok "trunk release"; else bad "trunk release"; fi
  else
    skip "trunk release (trunk CLI not on PATH)"
  fi
else
  skip "trunk release (crates/stmary-web not created yet — stage B1)"
fi

step "cargo build --release -p stmary-server"
if [ -d crates/stmary-server ]; then
  if cargo build --release -p stmary-server; then ok "server release"; else bad "server release"; fi
else
  skip "server release (crates/stmary-server not created yet — stage F)"
fi

if [ "$FAIL" -ne 0 ]; then
  printf '\n\033[1;31mbuild.sh: FAILURES above\033[0m\n'
  exit 1
fi
printf '\n\033[1;32mbuild.sh: all runnable steps green\033[0m\n'
