#!/bin/bash
# Runs the monitor window in a virtual X server only, never on the live desktop (env -i, a private XDG_RUNTIME_DIR and PipeWire with a
# null sink, openbox without frames), to check and screenshot the version by the title and its About tooltip.
# Usage: scripts/virtual/run-version.sh OUT_DIR   (CARGO_TARGET_DIR must hold the window's build; PROFILE=release picks release;
#   VERSION_AT is where the label sits, client pixels)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-version.sh OUT_DIR}")
rm -rf "$out"; mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/${PROFILE:-debug}/monitor
[ -x "$bin" ] || { echo "no binary at $bin" >&2; exit 2; }
pw=$("$here/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm LANG=C.UTF-8 \
  VERSION_AT="${VERSION_AT:-}" MONITOR_AUDIO=pipewire MONITOR_LOG=1 MONITOR_EXIT_AFTER_MS=30000 \
  xvfb-run -a -s "-screen 0 1280x900x24 -nolisten tcp" dbus-run-session -- "$here/drive-version.sh" "$out" "$bin"
