# Handoff

Running notes, newest first.

## 2026-12-04: the version shows in the window

- Ask: "There should also be a version that shows on the app, to help us know what version is installed." The title bar has `v1.0.1 · 1a2b3c4` small after "SongNotes monitor", with an About tooltip (`About: SongNotes monitor 1.0.1 · build 1a2b3c4`); `--version` prints `monitor 1.0.1 (1a2b3c4)`.
- `desktop/build.rs` stamps it (`desktop/src/version.rs`, the same file as the drum machine's): the short hash only when the crate is tracked by the git checkout around it, `-dirty` for uncommitted tracked changes, `dev` for a debug build; a source tarball shows the plain version, `SONGNOTES_GIT_HASH` overrides. See docs/packaging.md.
- Checked: 6 tests in `desktop/` (`cargo test` there; CI still does not build `desktop/`, see docs/ci-patch), a release build from a `git archive` tarball (plain `monitor 1.0.1`), `scripts/virtual/run-version.sh` on a virtual display.

## 2026-12-04: Windows and macOS builds

- What changed: the desktop window now builds and draws without a system title bar on Windows (x86_64) and macOS (Apple Silicon), with its own window controls (upper right on Windows, upper left on macOS; the system traffic lights are moved off the window). PipeWire stays Linux only. New `scripts/dist-windows.ps1`, `scripts/dist-macos.sh` and the Release workflow (`windows-2022` and `macos-15` runners) make the zip, exe, dmg and tar.gz; `release.toml` lists them. Release is 1.0.1 because 1.0.0 was tagged before this work.
- Checked: macOS aarch64 `cargo check` on a real Mac build host, Windows `cargo check` for the gnu target on Linux, fmt, clippy `-D warnings`. Not tested: the window on real Windows or macOS (title bar drag, controls, hidden traffic lights); only the release workflow's `--version` smoke runs there.
- Not done: no Authenticode or Developer ID signing and no notarization (no credentials; docs/packaging.md lists what is needed), no WiX installer, no Windows arm64.

## 2026-12-04: release packaging for 1.0.0

- Linux packaging: `scripts/dist-linux.sh`, `dist-linux-container.sh`, `package-smoke.sh`, `sign-dist.sh` and `post-release.sh`, nfpm configs and the desktop entry in `packaging/`, the Arch recipe in `packaging/arch`.
- `release.toml` has the platform matrix, GitHub files and TAUR package; the homepage is https://songnotes.weirdbrains.com everywhere; README and `docs/packaging.md` rewritten for users; host names, scratch paths and personal names removed from docs.
- Checked: fmt, clippy `-D warnings`, workspace tests, `run validate`.

## 2026-12-04: weirdnet-streaming

- `monitor-core` and the window depend on weirdnet-streaming 0.1.0 (and weirdnet-audio-record 0.3, which uses the same stream types) instead of weirdnet-audio-stream 0.3. The local `PeerTable` is gone; the crate's `remote::PeerTable` is used. The earlier uncommitted chromeless work is its own commit (ecfdd60, after `cargo build` updated the window's lock for x11rb).
- Checked: fmt, clippy `-D warnings`, workspace tests, window build with `--locked`; virtual display `run-monitor.sh` (debug window; metronome, two `route_link` drum machines, record, trim, re-export, stop): 22 checks, all pass.

## 2026-12-04: per-app launcher icon

- `branding/icon.svg` is this app'''s icon (ink rounded square, logo F'''s smooth ring, a magenta record dot with a headphone arc). `logo-white.svg` / `logo-black.svg` are the shared note-in-the-ring mark, drawn with the same ring. The title bar embeds `icon.svg`. No Android app or Linux packages here yet; `icon-foreground.svg` and `scripts/branding/apply-icon.sh` are ready for when there are.

## 2026-12-03: the SongNotes theme

- `vendor/songnotes-theme` is a copy of the drum machine's `crates/songnotes-theme` (do not edit it here: change it there and run its `scripts/theme/sync.sh ../monitor`). It is a root workspace member, so its contrast tests run in CI; `desktop/` depends on it by path.
- `desktop/src/app.rs`: the named colours now point at tokens (`theme::INK`, `ACCENT_ON`, `REC`, `JADE`, `WARN`, …), on buttons take `theme::text_on` (ink on magenta and yellow), the open field has the jade focus border. The title bar draws `branding/icon.svg` (GPUI `img`, 18 px) before the title.
- Checked: fmt, clippy and tests at the root and in `desktop/`; the virtual-display run passes every check, screenshots in `~/logs/theme/monitor`.

## 2026-12-03: a ready-to-push CI job for desktop/

- `docs/ci-patch/` holds a patch (and the whole `ci.yml` after it) that adds a `desktop` job: GPUI packages, then `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo build --locked` in `desktop/`. It is not pushed as a workflow because this token has no `workflow` scope; `docs/ci-patch/README.md` says how to apply and push it.
- The same three commands pass locally in `desktop/`, and the patch applies with `git am` on this commit.

## 2026-12-03: (B) every shown value editable

- What changed:
  - The trim and the tempo are typed fields. The desk holds the text (`Action::BeginTyping(Typed)`, `TypingKey`, `CancelTyping`, and `TypeValue` for a whole text).
  - A typed tempo goes to the host as `Control::Tempo`; the host decides, and the toolbar shows what it plans.
  - The position text no longer repeats the tempo.
  - Read-only by design: latency records and their quality (reported, measured or estimated), link state and delay, meters, record time.
- Checked:
  - `tests/desk.rs` covers the typed tempo (in the transport test) and `a_trim_is_typed_with_a_sign_held_to_range_or_refused`.
  - `scripts/virtual/run-monitor.sh` passes all its checks, including typing a -3.5 ms trim, a click elsewhere cancelling, and typing 120 BPM (the toolbar showed 120 BPM a bar later).
  - The window's environment is now read at start (a read taken later came back empty).
- Still not in CI: `desktop/`. A ready workflow patch is in the session report.

## 2026-12-03: the monitor window (S1b)

- What changed: `desktop/` holds the GPUI window (binary `monitor`), a thin shell over `monitor_core::desk`, in its own workspace (excluded from the root) like the controller's, because the CI runner lacks GPUI's packages and this box cannot push workflow files. A chromeless window: title bar; a toolbar with Start and Stop (the session transport), bar, beat and tempo, Record (shows "Waiting for the bar", then the time), Export and the message; a card per source (kind and port, meter with clip light, latency record and quality, the link's state and whole delay, Arm, trim −/+ 1 ms and 0) and the mix meter. Arguments: `--live NAME=LINKFILE:NODE/PORT[:device]`, `--transport`, `--register`, `--align`, `--out`. Environment: `MONITOR_AUDIO`, `MONITOR_LOG`, `MONITOR_EXIT_AFTER_MS`.
- Checked in a private virtual display (`scripts/virtual/run-monitor.sh`: xvfb, openbox, a private PipeWire null sink, `env -i`; the window's environment showed `DISPLAY=:99` and the private runtime dir): with a waiting metronome host and two drum machines (dm2 a simulated device with 1024 frames), silent before Start (peak 0), sounding after (peak 32767); dm2 disarmed and armed; Record waited for the next bar (1.02 s) and the second press wrote `take-1` (three raw sources, `mix.wav`, `manifest.json`, `aligned/`); two trim presses read +2.00 ms and Export rewrote the manifest with trim 96; Stop silenced the session (peak 0). All 21 checks passed.
- Checks: root fmt, clippy, tests; `desktop/` fmt, clippy, release build.
- Not tested: Wayland (X11 in the virtual display only), a real sound card, two machines.

## 2026-12-03: the desk (the window's rules)

- What changed: `monitor_core::desk::Desk` over the session: `view()` gives sources (kind, meter, clip, armed, latency record in ms with its quality, the link's state and whole delay, trim in ms), the mix meter, the transport (rolling, tempo, bar and beat), the running take (waiting for its bar, seconds) and the last take's folder. `act()` takes Arm, Trim (ms), ResetTrim, Start and Stop (sent to the host through a `TransportLink`), Record (on the next bar while rolling, else at once; again to stop and write `take-N` with `aligned/`) and Export (the last take again with the current trims).
- Checks: `tests/desk.rs`: meters, arm, trims, a take written and loaded back with its trim, a re-aligned export after a trim change, nothing armed, no transport; with an in-process host 2 s ahead, Start and Stop reach it, the position reads bar 1 beat 2, and Record waits for the next bar exactly 1.5 s ahead. fmt, clippy, tests.

## 2026-12-03: the session clock and the headless S1b check

- What changed: `monitor_core::clock::next_bar_frame` (the mix frame where the next bar's audio arrives: the plan's bar on session time, put on this clock by the follower's offset, plus the alignment delay) and `bars_frames`. The mix tap is no longer limited; the limiter is on the device route only, so the mix as heard is the true sum and listening stays at full scale or below. New example `take`: hears stage apps over the network, follows a weirdnet-songnotes transport host and asks it to start (`transport.control`), records N bars from the next bar, writes the take (raw, `manifest.json`, `mix.wav`, `aligned/`), and checks it; `--trim` re-aligns into `trimmed/`.
- Proof (one machine, four processes: a metronome transport host that waits, drum machines `route_link send --name dm1` and `--name dm2 --device-latency 1024` following it, and `take --start --bars 8 --pair dm2:dm1 --trim dm2=48`; three runs):
  - The monitor started the session; the take started on the next bar, 1.08 s ahead; 19.28 s, no gaps, all three sources starting on the same frame.
  - The mix re-rendered from the stems equals the mix as heard exactly (0 difference; heard peak 1.05, above full scale, kept in the float file).
  - dm1's 63 or 64 hits against the 16th-note grid counted from the take's start: median +1.77 and +1.52 ms (10th to 90th percentile within +1.42 to +2.06).
  - dm2 (the simulated device) measured 1021 and 1030 frames late against a 1024-frame latency record; aligned, −3 and +6 frames (−0.06 and +0.12 ms) apart. A 48-frame trim moved it by 48 frames in the re-aligned export.
- Checks: `clock` unit test (bar before and after the start, offset and delay, stopped); fmt, clippy `-D warnings`, `cargo test --workspace`.
- Not tested: two machines; a real device-output tap (the latency here is simulated by the sender).

## 2026-12-03: the monitor on a router (S1b, core)

- What changed: `monitor_core::session::MonitorSession` on a weirdnet-audio-engine 0.5 router. Each source is a bus `mon/<id>` (its graph input) with a tap; stems feed the mix bus `mon/mix` (limited at 0 dBFS) to the device and its own tap; device outputs and talkback are recorded but never mixed (talkback starts disarmed). Sources are remote links (weirdnet-audio-stream 0.3 remote executor, aligned to one whole delay) or local renders. A take (`record`, or `record_from` a frame such as the next bar) has each armed source with its latency record and trim, plus the mix as heard (`heard`); `set_trim` re-aligns the last take for export (weirdnet-audio-record's `write` and `export_aligned`). Positions are mix-tap frames; a source tap's start is learned when the taps are drained, the mix first. Deps: weirdnet-audio-stream 0.3, weirdnet-songnotes 0.10, weirdnet-audio-engine 0.5.
- Checks: `tests/session.rs` (router rendered by hand, every signal computed from the absolute frame): two stems and a device output added at different times are placed exactly from the take's frame; the mix rendered from the stems equals the mix as heard (within 1e-5); the device output's measured offset is its 1000-frame latency record and aligned it lands on the stem; a 100-frame trim moves it and the written and aligned exports carry it. fmt, clippy `-D warnings`, `cargo test --workspace`.
- Next: the headless example with two drum machines, the session clock (start and record on a bar), the window.

## 2026-12-03: C6 talkback sources

- What changed: a stream with the `kind=talkback` parameter is always a `SourceKind::Talkback` source and starts disarmed. `add_source_in` asks `mic.listen` for it (`stream.subscribe` otherwise). The new `arm_in` asks `mic.record` (the speaker's consent) to arm it, and `start_in` asks `mic.record` again when a voice is armed. A take keeps voices beside the music and never mixes them (weirdnet-audio-record 0.2). songnotes is now 0.9.
- Checks: `tests/collab.rs::talkback_needs_its_own_rights_starts_disarmed_and_stays_out_of_the_mix`: refused without `mic.listen`, disarmed on arrival, arming waits for consent, a take without the grant has only the drums, and with the grant has both while the mix stays the drums only.

## 2026-12-03: C5 listening and takes gated by the collab project

- What changed: `monitor_core::collab`, with `Monitor::add_source_in` (needs `stream.subscribe`) and `start_in` (needs `stream.record`). Both decide through weirdnet-songnotes 0.8 `Stage`: the host's answers via the collab app, else the stored certificate, else locked. A refusal is `Locked { why, open, owner }`, and `owner` is set when consent is needed.
- Why: C5. The monitor has no window yet; its strip comes with S1b.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (3 tests), CI green.

## 2026-12-02: repo created; monitor-core started

- What changed: the workspace (layout like the drum machine), CI, release configuration (everything opted out, no releases planned), AGENTS.md. `monitor-core`: `Meter` (peak, RMS, a peak hold falling 20 dB per second, a clip light) and `Monitor` (sources with meters, arming, a take recorder that writes stems with latency records through weirdnet-audio-record).
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (2 tests: meter readings; a take with an unarmed source, latency alignment and the mix), release validate.
- Not tested: anything with real audio; no window yet.
- Next: S1b in the plan (the GPUI window, inputs from streams, the session clock follower, export).
