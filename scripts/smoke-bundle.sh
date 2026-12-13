#!/usr/bin/env bash
# Smoke test of the built macOS bundle (#38): launch it, check the process is
# still alive after 3 s, ask it to quit, and exit 0 when it is gone.
#
# Usage: scripts/smoke-bundle.sh ["path/to/aval desktop.app"]
#   default: target/bundle/aval desktop.app (what scripts/bundle-macos.sh builds)
#
# The app runs with its own config, state and runtime folders, so it never
# touches your settings, logs or running core. No core is started: the window
# opens on "connecting", which is all a smoke test needs.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(uname)" != "Darwin" ]; then
  echo "skip: smoke-bundle needs macOS"
  exit 0
fi

app=${1:-"target/bundle/aval desktop.app"}
exe="$app/Contents/MacOS/aval-desktop"
bundle_id=dev.aval.desktop
alive_after=3
quit_within=15

[ -x "$exe" ] || { echo "FAIL no executable at $exe (run scripts/bundle-macos.sh)" >&2; exit 1; }

# Short path: a unix socket path must fit in about 100 characters.
work=$(mktemp -d /tmp/aval-smoke.XXXXXX)
pid=
cleanup() {
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then kill -KILL "$pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/config" "$work/state" "$work/run"

XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_RUNTIME_DIR="$work/run" \
  "$exe" >"$work/out.log" 2>&1 &
pid=$!

sleep "$alive_after"
if ! kill -0 "$pid" 2>/dev/null; then
  status=0
  wait "$pid" || status=$?
  echo "FAIL the app exited within ${alive_after}s (status $status)" >&2
  tail -n 20 "$work/out.log" >&2 || true
  tail -n 20 "$work/state/aval/desktop/desktop.log" >&2 2>/dev/null || true
  pid=
  exit 1
fi
echo "ok   alive after ${alive_after}s (pid $pid)"

# Quit like the menu does; a watchdog stops an Apple Events prompt from hanging.
osascript -e "tell application id \"$bundle_id\" to quit" >/dev/null 2>&1 &
asker=$!
waited=0
while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt "$quit_within" ]; do
  sleep 1
  waited=$((waited + 1))
done
kill "$asker" 2>/dev/null || true

if kill -0 "$pid" 2>/dev/null; then
  # Apple Events were refused (no automation permission): ask with a signal.
  echo "note: the quit request was not honoured in ${quit_within}s; sending SIGTERM"
  kill -TERM "$pid"
  waited=0
  while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt 5 ]; do
    sleep 1
    waited=$((waited + 1))
  done
  if kill -0 "$pid" 2>/dev/null; then
    echo "FAIL the app did not quit" >&2
    exit 1
  fi
  via="SIGTERM"
else
  via="quit request"
fi

status=0
wait "$pid" || status=$?
pid=
echo "ok   quit by $via (status $status)"
echo "smoke ok"
