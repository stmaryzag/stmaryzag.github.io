#!/usr/bin/env bash
# serve-demo.sh — RUST_REBUILD_PLAN §1.4/§11.4: serve the demo build.
# Prefers `trunk serve` (dev live-reload); falls back to a static server over dist/.
set -uo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

if [ -f crates/stmary-web/Trunk.toml ] && command -v trunk >/dev/null 2>&1; then
  echo "serving via trunk (dev mode) → http://127.0.0.1:8080  (demo mode: open #/demo)"
  cd crates/stmary-web
  exec trunk serve
elif [ -d crates/stmary-web/dist ]; then
  echo "serving dist/ via python http.server → http://127.0.0.1:8080  (demo mode: open #/demo)"
  cd crates/stmary-web/dist
  exec python3 -m http.server 8080
else
  echo "nothing to serve yet: no crates/stmary-web (stage B1) and no dist/ build."
  echo "run scripts/build.sh after stage B1, then re-run scripts/serve-demo.sh"
  exit 1
fi
