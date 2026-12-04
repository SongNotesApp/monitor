#!/usr/bin/env bash
# Renders the Android launcher icons from this repo's logo slot.
#   branding/icon.svg            the full plate (rounded ink square, ring, glyph): legacy mipmap ic_launcher.png
#   branding/icon-foreground.svg the ring and glyph on a transparent field, scaled into the adaptive safe zone
# The background layer is near-black ink (#0A0D14). The desktop title bar and Linux packages read branding/icon.svg
# directly, so they need nothing here. Needs rsvg-convert. No-op (success) when this repo has no Android app.
set -euo pipefail
cd "$(dirname "$0")/../.."
command -v rsvg-convert >/dev/null || { echo "rsvg-convert not found" >&2; exit 1; }
res=app/android/app/src/main/res
if [ ! -d "$res" ]; then
  echo "no Android resources under $res: nothing to render"
  exit 0
fi
mkdir -p "$res/values" "$res/mipmap-anydpi-v26"
cat > "$res/values/ic_launcher_background.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#FF0A0D14</color>
</resources>
XML
cat > "$res/mipmap-anydpi-v26/ic_launcher.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background"/>
    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
</adaptive-icon>
XML
cp "$res/mipmap-anydpi-v26/ic_launcher.xml" "$res/mipmap-anydpi-v26/ic_launcher_round.xml"
# density: legacy plate size, adaptive foreground size (108 dp)
for d in mdpi:48:108 hdpi:72:162 xhdpi:96:216 xxhdpi:144:324 xxxhdpi:192:432; do
  dens=${d%%:*}; rest=${d#*:}; legacy=${rest%%:*}; fg=${rest#*:}
  mkdir -p "$res/mipmap-$dens"
  rsvg-convert -w "$legacy" -h "$legacy" branding/icon.svg -o "$res/mipmap-$dens/ic_launcher.png"
  rsvg-convert -w "$fg" -h "$fg" branding/icon-foreground.svg -o "$res/mipmap-$dens/ic_launcher_foreground.png"
  echo "wrote mipmap-$dens ($legacy plate, $fg foreground)"
done
