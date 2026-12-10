#!/usr/bin/env bash
# Builds target/bundle/"aval desktop.app" (arm64): release binary, Info.plist,
# AppIcon.icns, then signs and notarises when the credentials exist.
#
# Environment (all optional):
#   AVAL_BUNDLE_BINARY       use this binary and skip `cargo build --release`
#   AVAL_BUNDLE_OUT          output folder, default target/bundle
#   APPLE_SIGNING_IDENTITY   Developer ID Application identity, found in the
#                            keychain; absent or "-" gives an ad-hoc signature
#   APPLE_ID, APPLE_TEAM_ID, APPLE_APP_PASSWORD
#                            notarytool credentials; with a real identity and
#                            all three set the bundle is notarised and stapled
# No value of these variables is ever printed.
set -euo pipefail
set +x
cd "$(dirname "$0")/.."

name="aval desktop"
exe="aval-desktop"
out=${AVAL_BUNDLE_OUT:-target/bundle}
app="$out/$name.app"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "no version in Cargo.toml" >&2; exit 1; }

if [ -n "${AVAL_BUNDLE_BINARY:-}" ]; then
  binary=$AVAL_BUNDLE_BINARY
else
  cargo build --release -p aval-desktop
  binary=target/release/$exe
fi
[ -x "$binary" ] || { echo "binary not found: $binary" >&2; exit 1; }

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/$exe"
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist >"$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist" >/dev/null
iconutil -c icns packaging/macos/AppIcon.iconset -o "$app/Contents/Resources/AppIcon.icns"

identity=${APPLE_SIGNING_IDENTITY:-}
if [ -z "$identity" ] || [ "$identity" = "-" ]; then
  echo "no signing identity: ad-hoc signature only"
  codesign --force --deep --sign - "$app"
  notarise=0
else
  codesign --force --deep --options runtime --timestamp \
    --entitlements packaging/macos/entitlements.plist --sign "$identity" "$app"
  notarise=1
fi
codesign --verify --deep --strict "$app"

if [ "$notarise" = 1 ] && [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  ditto -c -k --keepParent "$app" "$work/notarise.zip"
  xcrun notarytool submit "$work/notarise.zip" --wait --output-format json \
    --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" \
    >"$work/result.json" 2>"$work/err.txt" || true
  status=$(plutil -extract status raw "$work/result.json" 2>/dev/null || echo unknown)
  id=$(plutil -extract id raw "$work/result.json" 2>/dev/null || true)
  if [ "$status" != "Accepted" ]; then
    echo "notarisation $status (submission ${id:-unknown})" >&2
    if [ -n "$id" ]; then
      xcrun notarytool log "$id" \
        --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" >&2 || true
    fi
    exit 1
  fi
  xcrun stapler staple "$app" >/dev/null
  xcrun stapler validate "$app"
  echo "notarised and stapled"
else
  echo "notarisation skipped: needs a signing identity and APPLE_ID, APPLE_TEAM_ID, APPLE_APP_PASSWORD"
fi

echo "bundle: $app (version $version)"
