#!/usr/bin/env bash
# Test of scripts/bundle-macos.sh with a stub binary: layout, Info.plist, icon
# sizes, ad-hoc signature, and the clean skip of signing and notarisation.
# macOS only. Run: scripts/tests/bundle_macos.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ "$(uname)" != "Darwin" ]; then
  echo "skip: bundle_macos test needs macOS"
  exit 0
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail=0
check() { # check "<what>" <command...>
  local what=$1
  shift
  if "$@" >/dev/null 2>&1; then
    echo "ok   $what"
  else
    echo "FAIL $what"
    fail=1
  fi
}

cp /usr/bin/true "$work/aval-desktop"
out="$work/bundle"
log="$work/log"

env -u APPLE_SIGNING_IDENTITY -u APPLE_ID -u APPLE_TEAM_ID -u APPLE_APP_PASSWORD \
  AVAL_BUNDLE_BINARY="$work/aval-desktop" AVAL_BUNDLE_OUT="$out" \
  scripts/bundle-macos.sh >"$log" 2>&1 || {
  cat "$log"
  echo "FAIL script exited non-zero"
  exit 1
}

app="$out/aval desktop.app"
plist="$app/Contents/Info.plist"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

check "binary is executable" test -x "$app/Contents/MacOS/aval-desktop"
check "Info.plist lints" plutil -lint "$plist"
check "bundle id" test "$(plutil -extract CFBundleIdentifier raw "$plist")" = "dev.aval.desktop"
check "bundle name" test "$(plutil -extract CFBundleName raw "$plist")" = "aval desktop"
check "executable key" test "$(plutil -extract CFBundleExecutable raw "$plist")" = "aval-desktop"
check "version equals Cargo.toml" test "$(plutil -extract CFBundleShortVersionString raw "$plist")" = "$version"
check "minimum macOS set" plutil -extract LSMinimumSystemVersion raw "$plist"
check "icon file key" test "$(plutil -extract CFBundleIconFile raw "$plist")" = "AppIcon"
check "icns exists" test -f "$app/Contents/Resources/AppIcon.icns"

# Every size of the icon set comes back out of the icns.
iconutil -c iconset "$app/Contents/Resources/AppIcon.icns" -o "$work/out.iconset"
for size in 16 32 128 256 512 1024; do
  found=0
  for png in "$work/out.iconset"/*.png; do
    [ "$(sips -g pixelWidth "$png" | awk '/pixelWidth/ {print $2}')" = "$size" ] && found=1
  done
  check "icon renders at ${size}px" test "$found" = 1
done

check "ad-hoc signature verifies" codesign --verify --deep --strict "$app"
check "skip of signing is said" grep -q "no signing identity" "$log"
check "skip of notarisation is said" grep -q "notarisation skipped" "$log"

# No secret value reaches the log.
secret="s3cret-value-for-the-test"
env APPLE_SIGNING_IDENTITY="-" APPLE_ID="x@example.test" APPLE_TEAM_ID="TEAM123456" \
  APPLE_APP_PASSWORD="$secret" \
  AVAL_BUNDLE_BINARY="$work/aval-desktop" AVAL_BUNDLE_OUT="$work/bundle2" \
  scripts/bundle-macos.sh >"$work/log2" 2>&1 || true
check "secret never in the log" test -z "$(grep -F "$secret" "$work/log2" || true)"

exit "$fail"
