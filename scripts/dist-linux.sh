#!/usr/bin/env bash
# Release build of the Linux desktop app and its packages, into dist/ (git-ignored):
#   monitor-VER-ARCH-unknown-linux-gnu.tar.gz and .zip: bin/songnotes-monitor, install.sh (user-level, no root),
#   share/ (desktop entry, icons), LICENSE, README.md
#   deb, rpm and Arch pkg.tar.zst as `songnotes-monitor` (desktop entry and icons) and `songnotes-monitor-standalone` (the binary only),
#   made with nfpm (packaging/nfpm/) when nfpm is on PATH; without it only the archives are made.
# Set CARGO_TARGET_DIR to a scratch directory outside the checkout first (AGENTS.md). Build paths are remapped so no
# build-machine path ends up in the binary.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
ver=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml | head -1)
[ -n "$ver" ] || { echo "no workspace version in Cargo.toml" >&2; exit 1; }
arch=$(uname -m)
target_dir=${CARGO_TARGET_DIR:-$root/target}
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$root=/build/songnotes-monitor --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/home/user"
prefix_maps="-ffile-prefix-map=$target_dir=/target -ffile-prefix-map=$root=/build/songnotes-monitor -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$HOME=/home/user"
export CFLAGS="${CFLAGS:-} $prefix_maps" CXXFLAGS="${CXXFLAGS:-} $prefix_maps"
cargo build --release --locked --manifest-path desktop/Cargo.toml

name="monitor-$ver-$arch-unknown-linux-gnu"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
b="$stage/$name"
install -Dm755 "$target_dir/release/monitor" "$b/bin/songnotes-monitor"
install -Dm755 packaging/linux/install.sh "$b/install.sh"
install -Dm644 packaging/linux/songnotes-monitor.desktop "$b/share/applications/songnotes-monitor.desktop"
install -Dm644 branding/icon.svg "$b/share/icons/hicolor/scalable/apps/songnotes-monitor.svg"
if command -v rsvg-convert >/dev/null; then
  for s in 48 128 256; do
    mkdir -p "$b/share/icons/hicolor/${s}x${s}/apps"
    rsvg-convert -w "$s" -h "$s" branding/icon.svg -o "$b/share/icons/hicolor/${s}x${s}/apps/songnotes-monitor.png"
  done
else
  echo "rsvg-convert not found: the archive carries the scalable icon only" >&2
fi
install -Dm644 LICENSE "$b/LICENSE"
install -Dm644 README.md "$b/README.md"
mkdir -p dist
rm -f "dist/$name.tar.gz" "dist/$name.zip"
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
( cd "$stage" && zip -qr "$root/dist/$name.zip" "$name" )

if command -v nfpm >/dev/null; then
  export SONGNOTES_MONITOR_VERSION="$ver" SONGNOTES_MONITOR_BUNDLE="$b"
  case "$arch" in x86_64) export SONGNOTES_MONITOR_ARCH=amd64 ;; aarch64) export SONGNOTES_MONITOR_ARCH=arm64 ;; *) echo "unknown arch $arch" >&2; exit 1 ;; esac
  for cfg in songnotes-monitor songnotes-monitor-standalone; do
    # Expand ${SONGNOTES_MONITOR_*} here so nothing depends on which fields nfpm expands itself.
    envsubst '${SONGNOTES_MONITOR_VERSION} ${SONGNOTES_MONITOR_ARCH} ${SONGNOTES_MONITOR_BUNDLE}' < "packaging/nfpm/$cfg.yaml" > "$stage/$cfg.yaml"
    for p in deb rpm archlinux; do
      nfpm package --config "$stage/$cfg.yaml" --packager "$p" --target dist/
    done
  done
else
  echo "nfpm not found: archives only (no deb, rpm or pkg.tar.zst)" >&2
fi
ls -l dist/
