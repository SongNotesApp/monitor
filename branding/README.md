# Logo slot

`icon.svg` is this app's icon: a near-black ink rounded square, logo F's smooth jade-to-cobalt (`#00C8A0` to `#0A5FD0`)
loop ring with a magenta (`#FF1070`) stripe, and a magenta record dot with a headphone arc in the centre. The title bar
draws it (embedded at build time) before the window title. Replace it with a new file of the same name.

The monitor has no Android app or Linux packages yet. `icon-foreground.svg` is the adaptive-icon foreground (ring and
glyph on a transparent field, scaled into the safe zone) for when it does; `scripts/branding/apply-icon.sh` will render it.
The shared brand mark is `logo-white.svg` and `logo-black.svg` (a note in the ring). Each SongNotes app keeps its own
`branding/icon.svg`; the theme sync script does not copy icons.
