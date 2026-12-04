#!/usr/bin/env bash
# Installs each package from dist/ into a throwaway container (never the host) and checks it: the binary runs, every shared
# library is found, the desktop entry validates and the icon is installed. Needs podman (or docker) and network access to the
# distributions' package mirrors. Usage: scripts/package-smoke.sh [deb|rpm|arch|all]
set -euo pipefail
cd "$(dirname "$0")/.."
engine=$(command -v podman || command -v docker) || { echo "need podman or docker" >&2; exit 2; }
which=${1:-all}
ver=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml | head -1)
check='set -e
songnotes-monitor --version
ldd "$(command -v songnotes-monitor)" | grep "not found" && { echo "MISSING LIBRARIES"; exit 1; } || echo "all shared libraries found"
test -f /usr/share/licenses/PKG/LICENSE && echo "license installed"
'
desktop='desktop-file-validate /usr/share/applications/songnotes-monitor.desktop && echo "desktop entry valid"
test -f /usr/share/icons/hicolor/256x256/apps/songnotes-monitor.png && echo "icon installed"
'
standalone_only='test ! -e /usr/share/applications/songnotes-monitor.desktop && echo "standalone has no desktop entry"
'
run() { # run NAME IMAGE INSTALL-COMMAND PKGFILE PKGNAME KIND
  echo "== $1: $4"
  local script=${3}$'\n'${check//PKG/$5}
  if [ "$6" = full ]; then script+=$desktop; else script+=$standalone_only; fi
  "$engine" run --rm -v "$PWD/dist:/dist:ro" "$2" bash -c "$script"
}
fail=0
for kind in full standalone; do
  n=songnotes-monitor; [ $kind = standalone ] && n=songnotes-monitor-standalone
  if [ "$which" = all ] || [ "$which" = deb ]; then
    run "debian" docker.io/library/debian:stable "apt-get update -qq && apt-get install -y -qq --no-install-recommends desktop-file-utils /dist/${n}_${ver}-1_amd64.deb >/dev/null" "${n}_${ver}-1_amd64.deb" $n $kind || fail=1
  fi
  if [ "$which" = all ] || [ "$which" = rpm ]; then
    run "fedora" docker.io/library/fedora:latest "dnf install -y -q desktop-file-utils /dist/${n}-${ver}-1.x86_64.rpm >/dev/null" "${n}-${ver}-1.x86_64.rpm" $n $kind || fail=1
  fi
  if [ "$which" = all ] || [ "$which" = arch ]; then
    run "arch" docker.io/library/archlinux:latest "pacman -Sy --noconfirm --needed desktop-file-utils >/dev/null 2>&1 && pacman -U --noconfirm /dist/${n}-${ver}-1-x86_64.pkg.tar.zst >/dev/null" "${n}-${ver}-1-x86_64.pkg.tar.zst" $n $kind || fail=1
  fi
done
[ $fail = 0 ] && echo "PACKAGES OK" || { echo "PACKAGE CHECK FAILED"; exit 1; }
