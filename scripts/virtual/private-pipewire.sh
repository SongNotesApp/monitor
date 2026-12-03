#!/bin/sh
# Start a private PipeWire and WirePlumber in a throwaway runtime dir and print its path.
# Stop with: kill $(cat DIR/pid) $(cat DIR/wp.pid); rm -r DIR
# Nothing here touches the user's session: env -i, own XDG dirs and socket, no D-Bus, no hardware (WirePlumber's audio,
# Bluetooth and camera features are disabled), one null sink.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dir=$(mktemp -d /tmp/dm-pw.XXXXXX)
chmod 700 "$dir"
mkdir -p "$dir/cfg/wireplumber/wireplumber.conf.d" "$dir/state"
cat >"$dir/cfg/wireplumber/wireplumber.conf.d/90-private.conf" <<'CONF'
wireplumber.profiles = {
  main = {
    hardware.audio = disabled
    hardware.bluetooth = disabled
    hardware.video-capture = disabled
  }
}
CONF
env -i HOME="$dir" PATH=/usr/bin XDG_RUNTIME_DIR="$dir" PIPEWIRE_RUNTIME_DIR="$dir" PIPEWIRE_REMOTE=pipewire-dm \
  pipewire -c "$here/private-pipewire.conf" >"$dir/pipewire.log" 2>&1 &
echo $! >"$dir/pid"
sleep 1
env -i HOME="$dir" PATH=/usr/bin XDG_RUNTIME_DIR="$dir" PIPEWIRE_RUNTIME_DIR="$dir" PIPEWIRE_REMOTE=pipewire-dm \
  XDG_CONFIG_HOME="$dir/cfg" XDG_STATE_HOME="$dir/state" XDG_CACHE_HOME="$dir/state" \
  wireplumber >"$dir/wireplumber.log" 2>&1 &
echo $! >"$dir/wp.pid"
sleep 2
echo "$dir"
