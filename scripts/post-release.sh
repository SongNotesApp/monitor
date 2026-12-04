#!/usr/bin/env bash
# After the GitHub release for VERSION exists: fills the Arch recipe (packaging/arch/songnotes-monitor-bin) and
# packaging/nix/release.json with the release's version and the sha256 of the x86_64 archive from dist/.
# Then: git commit, scripts/weirdnet-release/run taur VERSION --dry-run, and without --dry-run.
set -euo pipefail
cd "$(dirname "$0")/.."
ver=${1:?usage: scripts/post-release.sh VERSION}
f=dist/monitor-$ver-x86_64-unknown-linux-gnu.tar.gz
[ -f "$f" ] || { echo "$f not found" >&2; exit 1; }
sum=$(sha256sum "$f" | cut -d' ' -f1)
pkgver=${ver//-/_}
sed -i "s/^pkgver=.*/pkgver=$pkgver/; s/^_ver=.*/_ver=$ver/; s/^pkgrel=.*/pkgrel=1/; s/^sha256sums_x86_64=.*/sha256sums_x86_64=('$sum')/" packaging/arch/songnotes-monitor-bin/PKGBUILD
cat > packaging/nix/release.json <<J
{
  "version": "$ver",
  "x86_64-linux": {
    "url": "https://github.com/SongNotesApp/monitor/releases/download/v$ver/monitor-$ver-x86_64-unknown-linux-gnu.tar.gz",
    "sha256": "$sum"
  }
}
J
echo "recipe and release.json now at $ver (sha256 $sum)"
