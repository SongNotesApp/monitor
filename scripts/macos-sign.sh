#!/usr/bin/env bash
# Developer ID signing and notarization for the macOS release (macOS only; needs Xcode's command line tools).
#   scripts/macos-sign.sh app DIR    sign the app bundle and the bare binary in DIR (a release folder holding NAME.app and bin/),
#                                    then notarize and staple the app
#   scripts/macos-sign.sh dmg FILE   sign a disk image, notarize and staple it
# Controlled by environment variables; nothing is read from, or written to, the repository:
#   MACOS_SIGN_IDENTITY  a "Developer ID Application: ..." identity (name or SHA-1) in the keychain. Unset: this script does nothing
#                        and the caller keeps its ad-hoc signature.
#   NOTARY_PROFILE       a keychain profile made once with `xcrun notarytool store-credentials NAME`. Unset: signed, not notarized.
#   MACOS_ENTITLEMENTS   an entitlements plist for the hardened runtime (default: scripts/macos-entitlements.plist if it exists, else none).
# Hardened runtime and a secure timestamp are always used. The notarization id of each submission is printed.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mode=${1:?usage: macos-sign.sh app DIR | dmg FILE}
target=${2:?usage: macos-sign.sh app DIR | dmg FILE}
[ -n "${MACOS_SIGN_IDENTITY:-}" ] || { echo "macos-sign: MACOS_SIGN_IDENTITY not set, not signing"; exit 0; }
ent=${MACOS_ENTITLEMENTS:-}
[ -n "$ent" ] || { [ -f "$here/macos-entitlements.plist" ] && ent=$here/macos-entitlements.plist || true; }
sign() {
  if [ -n "$ent" ]; then
    codesign --force --options runtime --timestamp --entitlements "$ent" -s "$MACOS_SIGN_IDENTITY" "$@"
  else
    codesign --force --options runtime --timestamp -s "$MACOS_SIGN_IDENTITY" "$@"
  fi
}
notarize() { # FILE (a zip, dmg or pkg)
  [ -n "${NOTARY_PROFILE:-}" ] || { echo "macos-sign: NOTARY_PROFILE not set, not notarizing $1"; return 1; }
  local out id status
  out=$(xcrun notarytool submit "$1" --keychain-profile "$NOTARY_PROFILE" --wait 2>&1) || true
  echo "$out" | sed 's/^/  /'
  id=$(echo "$out" | sed -n 's/^ *id: \([0-9a-f-]*\).*/\1/p' | head -1)
  status=$(echo "$out" | sed -n 's/^ *status: //p' | tail -1)
  echo "notarization $1: id=$id status=$status"
  if [ "$status" != Accepted ]; then
    [ -n "$id" ] && xcrun notarytool log "$id" --keychain-profile "$NOTARY_PROFILE" 2>&1 | head -40 || true
    echo "macos-sign: notarization of $1 was not accepted" >&2; exit 1
  fi
}
case $mode in
  app)
    shopt -s nullglob
    for bin in "$target"/bin/*; do sign "$bin"; done
    for app in "$target"/*.app; do
      # Deepest code first: anything under Contents other than the main executable, then the bundle itself.
      while IFS= read -r f; do sign "$f"; done < <(find "$app/Contents" \( -name '*.dylib' -o -name '*.framework' -o -name '*.bundle' -o -name '*.xpc' \) -prune -print 2>/dev/null)
      sign "$app"
      codesign --verify --deep --strict --verbose=2 "$app"
      if [ -n "${NOTARY_PROFILE:-}" ]; then
        z=$(mktemp -d)/app.zip
        ditto -c -k --sequesterRsrc --keepParent "$app" "$z"
        notarize "$z"
        xcrun stapler staple "$app"
        xcrun stapler validate "$app"
      fi
    done ;;
  dmg)
    sign "$target"
    if [ -n "${NOTARY_PROFILE:-}" ]; then
      notarize "$target"
      xcrun stapler staple "$target"
      xcrun stapler validate "$target"
    fi ;;
  *) echo "usage: macos-sign.sh app DIR | dmg FILE" >&2; exit 2 ;;
esac
