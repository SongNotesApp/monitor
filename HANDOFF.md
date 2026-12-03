# Handoff

Running notes, newest first.

## 2026-12-03: C5 listening and takes gated by the collab project

- What changed: `monitor_core::collab`, with `Monitor::add_source_in` (needs `stream.subscribe`) and `start_in` (needs `stream.record`). Both decide through weirdnet-songnotes 0.8 `Stage`: the host's answers via the collab app, else the stored certificate, else locked. A refusal is `Locked { why, open, owner }`, and `owner` is set when consent is needed.
- Why: C5. The monitor has no window yet; its strip comes with S1b.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (3 tests), CI green.

## 2026-12-02: repo created; monitor-core started

- What changed: the workspace (layout like the drum machine), CI, release configuration (everything opted out, no releases planned), AGENTS.md. `monitor-core`: `Meter` (peak, RMS, a peak hold falling 20 dB per second, a clip light) and `Monitor` (sources with meters, arming, a take recorder that writes stems with latency records through weirdnet-audio-record).
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (2 tests: meter readings; a take with an unarmed source, latency alignment and the mix), release validate.
- Not tested: anything with real audio; no window yet.
- Next: S1b in the plan (the GPUI window, inputs from streams, the session clock follower, export).
