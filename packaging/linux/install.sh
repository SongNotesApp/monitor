#!/bin/sh
# Installs SongNotes Monitor for the current user (no root): ./install.sh [PREFIX], default ~/.local.
# ./install.sh --uninstall [PREFIX] removes what it installed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
remove=0
[ "${1:-}" = "--uninstall" ] && { remove=1; shift; }
prefix=${1:-${PREFIX:-$HOME/.local}}
files="bin/songnotes-monitor share/applications/songnotes-monitor.desktop share/icons/hicolor/scalable/apps/songnotes-monitor.svg"
for size in 48x48 128x128 256x256; do files="$files share/icons/hicolor/$size/apps/songnotes-monitor.png"; done
for f in $files; do
  if [ "$remove" = 1 ]; then rm -f "$prefix/$f"; continue; fi
  [ -f "$here/$f" ] || continue
  mkdir -p "$prefix/$(dirname "$f")"
  cp "$here/$f" "$prefix/$f"
done
if [ "$remove" = 1 ]; then echo "removed from $prefix"; else
  chmod 755 "$prefix/bin/songnotes-monitor"
  echo "installed to $prefix (run $prefix/bin/songnotes-monitor; put $prefix/bin on PATH if it is not)"
fi
