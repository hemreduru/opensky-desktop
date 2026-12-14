#!/bin/bash
set -euo pipefail
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
name="OpenSky-$version-$PLATFORM"
dest="dist/$name"
mkdir -p "$dest"
cp LICENSE PILOT.md "$dest"
git rev-parse HEAD > "$dest/REVISION"
case "$PLATFORM" in
  windows-x64)
    cp target/release/opensky-{desktop,mcp}.exe "$dest"
    if test -f target/release/WebView2Loader.dll; then cp target/release/WebView2Loader.dll "$dest"; fi
    "$dest/opensky-desktop.exe" --smoke-test
    python -m zipfile -c "dist/$name.zip" "$dest"
    ;;
  linux-x64)
    cp target/release/opensky-{desktop,mcp} "$dest"
    xvfb-run -a dbus-run-session -- "$dest/opensky-desktop" --smoke-test
    tar czf "dist/$name.tar.gz" -C dist "$name"
    ;;
  macos-arm64)
    test "$(uname -m)" = arm64
    app="$dest/OpenSky.app"
    mkdir -p "$app/Contents/MacOS"
    cp desktop/Info.plist "$app/Contents"
    plist="$app/Contents/Info.plist"
    plutil -insert CFBundleExecutable -string opensky-desktop "$plist"
    plutil -insert CFBundleIdentifier -string io.github.hemreduru.opensky "$plist"
    plutil -insert CFBundleName -string OpenSky "$plist"
    plutil -insert CFBundlePackageType -string APPL "$plist"
    plutil -insert CFBundleVersion -string "$version" "$plist"
    plutil -insert CFBundleShortVersionString -string "$version" "$plist"
    plutil -insert LSMinimumSystemVersion -string 14.0 "$plist"
    cp target/release/opensky-{access,desktop} "$app/Contents/MacOS"
    cp target/release/opensky-mcp "$dest"
    codesign --force --sign - "$app/Contents/MacOS/opensky-access"
    codesign --force --sign - "$app"
    codesign --verify --deep --strict "$app"
    "$app/Contents/MacOS/opensky-access" --check-permissions
    "$app/Contents/MacOS/opensky-desktop" --smoke-test
    ditto -c -k --keepParent "$dest" "dist/$name.zip"
    ;;
  *) exit 2 ;;
esac
mkdir -p packages
for archive in "dist/$name".*; do
  cp "$archive" packages/
done
