#!/bin/bash
set -euo pipefail
export GTK_MODULES=gail:atk-bridge
export NO_AT_BRIDGE=0
export GSETTINGS_BACKEND=memory
export XDG_SESSION_TYPE=x11
openbox >/dev/null 2>&1 &
wm=$!
trap 'kill "$wm" 2>/dev/null || true' EXIT
sleep 1
for app in mousepad pluma; do
  export OPENSKY_FIXTURE
  OPENSKY_FIXTURE="$(cat /proc/sys/kernel/random/uuid)"
  f="$RUNNER_TEMP/$OPENSKY_FIXTURE.txt"
  printf '%s' "$OPENSKY_FIXTURE" > "$f"
  "$app" "$f" >/dev/null 2>&1 &
  pid=$!
  sleep 3
  cargo test --workspace --locked --test native -- --ignored --nocapture
  cargo test --workspace --locked --test client mcp_native_editor -- --ignored --nocapture
  kill "$pid" || true
  wait "$pid" || true
done

export OPENSKY_BROWSER
OPENSKY_BROWSER="$(cat /proc/sys/kernel/random/uuid)"
google-chrome --user-data-dir="$RUNNER_TEMP/$OPENSKY_BROWSER" --no-first-run --no-default-browser-check --disable-background-networking --disable-gpu --app="file://$PWD/scripts/browser.html#$OPENSKY_BROWSER" >/dev/null 2>&1 &
browser=$!
sleep 4
cargo test --workspace --locked --test browser -- --ignored --nocapture
kill "$browser" || true
wait "$browser" || true
timeout 35s target/debug/opensky-desktop --smoke-test
