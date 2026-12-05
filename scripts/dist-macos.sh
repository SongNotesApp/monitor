#!/usr/bin/env bash
# Release build of the macOS desktop app into dist/ (Apple Silicon only, aarch64): SongNotes Monitor.app in
# monitor-VER-aarch64-apple-darwin.zip and .dmg, and the app plus the bare binary in .tar.gz.
# The app is ad-hoc signed (codesign -s -) unless MACOS_SIGN_IDENTITY names a Developer ID Application identity in the keychain: then the
# app, the bare binary and the dmg are signed with it and the hardened runtime, and with NOTARY_PROFILE (a notarytool keychain profile)
# the app and the dmg are notarized and stapled (scripts/macos-sign.sh). Unsigned builds ask Gatekeeper the first time (right-click,
# Open). Build paths are remapped out of the binary.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
ver=$(awk '/^\[workspace.package\]/{f=1;next} /^\[/{f=0} f && $1=="version"{gsub(/"/,"",$3);print $3;exit}' Cargo.toml)
[ -n "$ver" ] || { echo "no workspace version in Cargo.toml" >&2; exit 1; }
t=aarch64-apple-darwin
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target}
export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-13.0}
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$root=/build/monitor --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/Users/user"
prefix_maps="-ffile-prefix-map=$CARGO_TARGET_DIR=/target -ffile-prefix-map=$root=/build/monitor -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$HOME=/Users/user"
export CFLAGS="${CFLAGS:-} $prefix_maps" CXXFLAGS="${CXXFLAGS:-} $prefix_maps"
cargo build --release --locked --manifest-path desktop/Cargo.toml --target "$t"
name="monitor-$ver-$t"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
b="$stage/$name"
app="$b/SongNotes Monitor.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$b/bin"
install -m755 "$CARGO_TARGET_DIR/$t/release/monitor" "$app/Contents/MacOS/songnotes-monitor"
install -m755 "$CARGO_TARGET_DIR/$t/release/monitor" "$b/bin/songnotes-monitor"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>SongNotes Monitor</string>
  <key>CFBundleDisplayName</key><string>SongNotes Monitor</string>
  <key>CFBundleIdentifier</key><string>org.songnotes.monitor</string>
  <key>CFBundleExecutable</key><string>songnotes-monitor</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$ver</string>
  <key>CFBundleVersion</key><string>$ver</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key><true/>

</dict></plist>
P
if command -v rsvg-convert >/dev/null && command -v iconutil >/dev/null; then
  set_dir="$stage/icon.iconset"; mkdir -p "$set_dir"
  for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s branding/icon.svg -o "$set_dir/icon_${s}x${s}.png"
    rsvg-convert -w $((s * 2)) -h $((s * 2)) branding/icon.svg -o "$set_dir/icon_${s}x${s}@2x.png"
  done
  iconutil -c icns "$set_dir" -o "$app/Contents/Resources/icon.icns"
else
  echo "rsvg-convert or iconutil not found: the app has no icon" >&2
fi
if [ -z "${MACOS_SIGN_IDENTITY:-}" ]; then
  codesign --force --deep -s - "$app"
  echo "signing: ad-hoc (not Developer ID signed or notarized)"
else
  scripts/macos-sign.sh app "$b"
  echo "signing: Developer ID${NOTARY_PROFILE:+, notarized}"
fi
codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/songnotes-monitor" --version
install -m644 LICENSE "$b/LICENSE"
install -m644 README.md "$b/README.md"
mkdir -p dist
rm -f "dist/$name.zip" "dist/$name.tar.gz" "dist/$name.dmg"
( cd "$stage" && ditto -c -k --sequesterRsrc --keepParent "$name" "$root/dist/$name.zip" )
tar -C "$stage" -czf "dist/$name.tar.gz" "$name"
hdiutil create -quiet -volname "SongNotes Monitor" -srcfolder "$b" -ov -format UDZO "dist/$name.dmg"
scripts/macos-sign.sh dmg "dist/$name.dmg"
ls -l dist/
