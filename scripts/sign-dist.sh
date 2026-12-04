#!/usr/bin/env bash
# Signs every package and archive in dist/ with a detached binary gpg signature (FILE.sig), using the WeirdBrains
# package key. Run it on the machine that holds the key; the key is never exported. Skips files already signed.
set -euo pipefail
cd "$(dirname "$0")/.."
key=E05FF9A93D096A3B2EC58E59EBB13A175E6D2B42
command -v gpg >/dev/null || { echo "gpg not found" >&2; exit 1; }
gpg --list-secret-keys "$key" >/dev/null 2>&1 || { echo "the signing key is not on this machine" >&2; exit 1; }
n=0
for f in dist/*.pkg.tar.zst dist/*.deb dist/*.rpm dist/*.tar.gz dist/*.zip dist/*.dmg dist/*.exe; do
  [ -f "$f" ] || continue
  [ -s "$f.sig" ] && continue
  gpg --batch --yes --detach-sign --local-user "$key" -o "$f.sig" "$f"
  gpg --verify "$f.sig" "$f" 2>/dev/null
  n=$((n + 1))
done
echo "signed $n file(s)"
for f in dist/*.pkg.tar.zst; do [ -s "$f.sig" ] || { echo "missing signature: $f" >&2; exit 1; }; done
