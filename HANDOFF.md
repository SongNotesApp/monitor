# Handoff

Running notes, newest first.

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
