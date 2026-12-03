# Handoff

Running notes, newest first.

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
