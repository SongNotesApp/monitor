#!/bin/bash
# Runs inside the virtual X server (called by run-monitor.sh). Starts the transport host, two drum machines and the window, drives it
# with xdotool, listens on the private null sink and writes a report.
set -uo pipefail
out=$1 bin=$2 ex=$3
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
expect_msg() { for _ in $(seq 50); do grep -q "^message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
t=$out/run; mkdir -p "$t"; : >"$t/allow"
"$ex/metronome" host --link "$t/tl" --bpm 100 --start-in 100000 --seconds 300 >"$out/host.log" 2>&1 & host=$!
for _ in $(seq 50); do [ -s "$t/tl" ] && break; sleep 0.1; done
"$ex/route_link" send --name dm1 --link "$t/dm1-link" --allow "$t/allow" --transport "$t/tl" --seconds 300 >"$out/dm1.log" 2>&1 & d1=$!
"$ex/route_link" send --name dm2 --device-latency 1024 --link "$t/dm2-link" --allow "$t/allow" --transport "$t/tl" --seconds 300 >"$out/dm2.log" 2>&1 & d2=$!
for _ in $(seq 50); do [ -s "$t/dm1-link" ] && [ -s "$t/dm2-link" ] && break; sleep 0.2; done
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
MONITOR_AUDIO=pipewire MONITOR_LOG=1 MONITOR_EXIT_AFTER_MS=120000 "$bin" --transport "$t/tl" --live dm1="$t/dm1-link:dm1/out" \
  --live dm2="$t/dm2-link:dm2/out:device" --register "$t/allow" --align 80 --out "$out/takes" >>"$log" 2>&1 &
pid=$!
sleep 0.3
envs=$(tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PIPEWIRE_RUNTIME_DIR)=' | sed 's/^/   /')
trap 'kill $pid $wm $d1 $d2 $host 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
say "status: $(grep '^monitor ' "$log" | sed 's/^monitor [^ ]* · //')"
# read at the start: later the process's environment block can be overwritten, and the read comes back empty
say "environment of the window (read at start):"
echo "$envs" | tee -a "$report"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
eval "$(xdotool getwindowgeometry --shell "$win")"
say "window ${WIDTH}x${HEIGHT}"
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
peak() { # peak SECONDS: the null sink's peak (0 to 32768) over SECONDS
  rm -f "$out/cap.raw"
  pw-record --target dm-null-sink -P stream.capture.sink=true --rate 48000 --channels 2 --format s16 "$out/cap.raw" 2>>"$out/capture.log" &
  local rec=$!
  sleep "$1"
  kill $rec 2>/dev/null; wait $rec 2>/dev/null
  od -An -v -t d2 -w2 "$out/cap.raw" | awk 'BEGIN{m=0} {v=$1<0?-$1:$1; if(v>m)m=v} END{print m}'
}
louder() { [ "$1" -gt "$2" ]; }
quieter() { [ "$1" -lt "$2" ]; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.2; xdotool click 1; sleep 0.4; }
sleep 4
shot 01-waiting
# button positions in the client area, from 01-waiting.png (MONITOR_COORDS overrides: a file of shell assignments)
START_X=44 START_Y=48 STOP_X=118 STOP_Y=48 REC_X=380 REC_Y=48 EXPORT_X=470 EXPORT_Y=48
ARM_DM2_X=230 ARM_DM2_Y=290 TRIM_UP_DM2_X=230 TRIM_UP_DM2_Y=340 TRIM_DM2_X=245 TRIM_DM2_Y=321 TEMPO_X=290 TEMPO_Y=48
[ -n "${MONITOR_COORDS:-}" ] && . "$MONITOR_COORDS"

say "== transport and sound =="
q=$(peak 1); say "before the start: peak $q"
click $START_X $START_Y; check "Start asks the host" expect_msg "asked the host to start"
sleep 3
p=$(peak 2); say "after the start: peak $p"; shot 02-playing
check "the mix sounds once the session starts" louder "$p" 1000
check "it was silent before" quieter "$q" 100

say "== arm =="
click $ARM_DM2_X $ARM_DM2_Y; check "dm2 disarms" expect_msg "dm2 disarmed"
click $ARM_DM2_X $ARM_DM2_Y; check "dm2 arms again" expect_msg "dm2 armed"

say "== record on the bar, trim, export =="
click $REC_X $REC_Y; check "Record waits for the next bar" expect_msg "recording from the next bar"
sleep 0.3; shot 03-waiting-for-bar
sleep 6; shot 04-recording
click $REC_X $REC_Y; check "Record again writes the take" expect_msg "take-1: 3 sources"
for f in dm1.wav dm2.wav heard.wav mix.wav manifest.json aligned/dm2.wav aligned/mix.wav; do check "take-1/$f exists" test -s "$out/takes/take-1/$f"; done
click $TRIM_UP_DM2_X $TRIM_UP_DM2_Y; click $TRIM_UP_DM2_X $TRIM_UP_DM2_Y; check "trim moves 1 ms a press" expect_msg "dm2 trim +2.00 ms"
click $EXPORT_X $EXPORT_Y; check "Export re-aligns" expect_msg "re-aligned with the current trims"
check "the manifest carries the trim" grep -q '"trim": 96' "$out/takes/take-1/manifest.json"
say "files: $(cd "$out/takes" && find . -type f -printf '%p %s bytes; ')"

say "== typed trim and tempo =="
key() { xdotool key --window "$win" "$1"; sleep 0.15; }
click $TRIM_DM2_X $TRIM_DM2_Y
for k in BackSpace BackSpace BackSpace BackSpace BackSpace minus 3 period 5 Return; do key $k; done
check "typing -3.5 sets the dm2 trim" expect_msg "dm2 trim -3.50 ms"
click $TRIM_DM2_X $TRIM_DM2_Y; key 7; click 700 400; check "a click elsewhere cancels" expect_msg "unchanged"
click $TEMPO_X $TEMPO_Y
for k in BackSpace BackSpace BackSpace 1 2 0 Return; do key $k; done
check "typing 120 asks the host" expect_msg "asked the host for 120 BPM"
sleep 4; shot 04b-tempo   # the toolbar shows 120 BPM once the host has it (see the screenshot)

say "== stop =="
click $STOP_X $STOP_Y; check "Stop asks the host" expect_msg "asked the host to stop"
sleep 2
s=$(peak 2); say "after the stop: peak $s"; shot 05-stopped
check "the session stops sounding" quieter "$s" 100
[ $fail -eq 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
