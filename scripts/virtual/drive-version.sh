#!/bin/bash
# Runs inside the virtual X server (called by run-version.sh): `--version` prints the build's stamp, the version shows small by the
# title, and hovering it shows the About tooltip. Writes a report and two screenshots.
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
v=$("$bin" --version)
say "--version: $v"
check "--version starts with the name and a version" bash -c "[[ '$v' =~ ^monitor\ [0-9]+\.[0-9]+\.[0-9]+ ]]"
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
"$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1.5
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
xdotool mousemove --window "$win" 600 400; sleep 1
import -window "$win" "$out/01-version.png" 2>/dev/null && say "screenshot 01-version.png (virtual display)"
read -r x y <<<"${VERSION_AT:-200 16}"
xdotool mousemove --window "$win" "$((x - 4))" "$y"; sleep 0.3; xdotool mousemove --window "$win" "$x" "$y"; sleep 2.5
import -window "$win" "$out/02-about.png" 2>/dev/null && say "screenshot 02-about.png (virtual display)"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ]
