#!/bin/bash
# Runs the monitor window in a virtual X server only, never on the live desktop: env -i, a private XDG_RUNTIME_DIR, no inherited
# DISPLAY or WAYLAND_DISPLAY, a private PipeWire with a null sink (nothing audible), openbox as the window manager (scripts/virtual/openbox-rc.xml, no window frames). Beside it: a
# weirdnet-songnotes metronome hosting the session transport (waiting to be started) and two drum machines following it
# (`route_link send --name dm1`, and `--name dm2 --device-latency 1024` as a device output). The window starts the session,
# records a take on the bar, trims, re-exports and stops.
# Usage: scripts/virtual/run-monitor.sh OUT_DIR   (CARGO_TARGET_DIR must hold the window, `cargo build --release --manifest-path
#   desktop/Cargo.toml`, the drum machine's `cargo build --release -p drummachine-live --example route_link` and weirdnet-songnotes'
#   `cargo build --release --example metronome`; MONITOR_COORDS overrides the button positions: a file of shell assignments)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-monitor.sh OUT_DIR}")
rm -rf "$out"; mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/${PROFILE:-release}/monitor
ex=$CARGO_TARGET_DIR/release/examples
[ -x "$bin" ] && [ -x "$ex/route_link" ] && [ -x "$ex/metronome" ] || { echo "build the window and the examples first" >&2; exit 2; }
pw=$("$here/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm LANG=C.UTF-8 \
  MONITOR_COORDS="${MONITOR_COORDS:-}" \
  xvfb-run -a -s "-screen 0 1280x900x24 -nolisten tcp" dbus-run-session -- "$here/drive-monitor.sh" "$out" "$bin" "$ex"
