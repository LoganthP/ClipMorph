#!/usr/bin/env bash
# Prepares a desktop session for the end-to-end test. Run inside an X display and D-Bus session:
#   xvfb-run -a -s "-screen 0 1400x900x24" dbus-run-session -- bash scripts/e2e.sh target/debug/ClipMorph
set -euo pipefail
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
eval "$(printf 'e2e' | gnome-keyring-daemon --unlock --components=secrets)"
openbox &
sleep 1
python3 "$(dirname "$0")/../e2e/run.py" "$@"
