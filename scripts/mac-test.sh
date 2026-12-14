#!/bin/bash
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
grants="$(target/debug/opensky-access --check-permissions)"
if ! printf '%s' "$grants" | python3 -c 'import json,sys; p=json.load(sys.stdin); sys.exit(0 if p.get("screen") and p.get("accessibility") else 1)'; then
  echo "Native macOS pilot skipped. Existing Accessibility and Screen Recording permissions are required."
  exit 0
fi
if [[ "$1" == editor ]]; then
export OPENSKY_FIXTURE
OPENSKY_FIXTURE="$(uuidgen | tr '[:upper:]' '[:lower:]')"
file="$RUNNER_TEMP/$OPENSKY_FIXTURE.txt"
printf '%s' "$OPENSKY_FIXTURE" > "$file"
open -a TextEdit "$file"
sleep 4
cargo test --workspace --locked --test native -- --ignored --nocapture
cargo test --workspace --locked --test client mcp_native_editor -- --ignored --nocapture
exit 0
fi

if test -x "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"; then
  export OPENSKY_BROWSER
  OPENSKY_BROWSER="$(uuidgen | tr '[:upper:]' '[:lower:]')"
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --no-first-run --no-default-browser-check --disable-background-networking --user-data-dir="$RUNNER_TEMP/$OPENSKY_BROWSER" --app="file://$PWD/scripts/browser.html#$OPENSKY_BROWSER" </dev/null >/dev/null 2>&1 &
  browser=$!
  trap 'kill "$browser" 2>/dev/null || true' EXIT
  sleep 5
  cargo test --workspace --locked --test browser -- --ignored --nocapture
else
  echo "Chrome is unavailable on this macOS runner."
fi
