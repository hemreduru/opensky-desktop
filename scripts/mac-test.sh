#!/bin/bash
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
grants="$(target/debug/opensky-access --check-permissions)"
if ! printf '%s' "$grants" | python3 -c 'import json,sys; p=json.load(sys.stdin); sys.exit(0 if p.get("screen") and p.get("accessibility") else 1)'; then
  echo "Native macOS pilot skipped. Existing Accessibility and Screen Recording permissions are required."
  exit 0
fi
export OPENSKY_FIXTURE
OPENSKY_FIXTURE="$(uuidgen | tr '[:upper:]' '[:lower:]')"
file="$RUNNER_TEMP/$OPENSKY_FIXTURE.txt"
printf '%s' "$OPENSKY_FIXTURE" > "$file"
open -a TextEdit "$file"
sleep 4
cargo test --workspace --locked --test native -- --ignored --nocapture
cargo test --workspace --locked --test client mcp_native_editor -- --ignored --nocapture
