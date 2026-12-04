#!/usr/bin/env bash
# Runs scripts/dist-linux.sh inside an Ubuntu 24.04 container so the binary needs no newer glibc than 2.39 (a host with a newer
# glibc builds binaries that stock Debian and Ubuntu cannot run). Needs podman or docker and network access; the Rust toolchain is
# installed in the container with rustup. nfpm: set NFPM_DIR to a directory holding the `nfpm` binary (it is mounted read-only).
# Output goes to dist/. CARGO_TARGET_DIR (host scratch directory) keeps the build cache between runs.
set -euo pipefail
cd "$(dirname "$0")/.."
engine=$(command -v podman || command -v docker) || { echo "need podman or docker" >&2; exit 2; }
: "${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR to a scratch directory outside the checkout}"
mkdir -p "$CARGO_TARGET_DIR" dist
nfpm_mount=()
[ -n "${NFPM_DIR:-}" ] && nfpm_mount=(-v "$NFPM_DIR:/opt/nfpm:ro")
"$engine" run --rm -v "$PWD:/src" -v "$CARGO_TARGET_DIR:/target" "${nfpm_mount[@]}" -e CARGO_TARGET_DIR=/target -w /src docker.io/library/ubuntu:24.04 bash -euc '
export DEBIAN_FRONTEND=noninteractive PATH=/opt/nfpm:/root/.cargo/bin:$PATH
apt-get update -qq
apt-get install -y -qq --no-install-recommends ca-certificates curl build-essential git zip gettext-base librsvg2-bin libasound2-dev libpipewire-0.3-dev libspa-0.2-dev clang libclang-dev pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev libfontconfig-dev libvulkan-dev >/dev/null
curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
git config --global --add safe.directory /src
scripts/dist-linux.sh
'
