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

export OPENSKY_BROWSER
OPENSKY_BROWSER="$(uuidgen | tr '[:upper:]' '[:lower:]')"
fixture="$RUNNER_TEMP/WebKitFixture.app"
mkdir -p "$fixture/Contents/MacOS" "$fixture/Contents/Resources"
cp scripts/browser.html "$fixture/Contents/Resources/"
xcrun swiftc -swift-version 5 scripts/webkit-fixture.swift -o "$fixture/Contents/MacOS/WebKitFixture"
plist="$fixture/Contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleExecutable -string WebKitFixture "$plist"
plutil -insert CFBundleName -string WebKitFixture "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleIdentifier -string io.github.hemreduru.opensky.test "$plist"
codesign --force --sign - "$fixture"
open -n "$fixture" --stdout "$RUNNER_TEMP/fixture.log" --stderr "$RUNNER_TEMP/fixture-errors.log" --args "$OPENSKY_BROWSER"
trap 'cat "$RUNNER_TEMP/fixture.log" || true; head -10 "$RUNNER_TEMP/fixture-errors.log" || true' EXIT
sleep 4
printf '%s\n' '{"op":"windows","owner":0}' | target/debug/opensky-access | python3 -c 'import json,sys; print("Visible fixture count",sum("Fixture" in w["app"] for w in json.load(sys.stdin)))'
cargo test --workspace --locked --test browser -- --ignored --nocapture
