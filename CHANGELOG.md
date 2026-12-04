# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

- Streaming comes from the published [weirdnet-streaming](https://crates.io/crates/weirdnet-streaming) 0.1 (the successor of weirdnet-audio-stream), with its shared `PeerTable` in place of a local copy; `weirdnet-audio-record` is 0.3.

- This app'''s launcher icon: `branding/icon.svg` is a near-black ink rounded square, logo F'''s smooth jade-to-cobalt loop ring with a magenta stripe, and a magenta record dot with a headphone arc in the centre. The title bar draws it. `icon-foreground.svg` is the adaptive-icon foreground for when an Android app exists; `scripts/branding/apply-icon.sh` will render it. The shared brand mark stays in `logo-white.svg` and `logo-black.svg`.

- The SongNotes theme. The window takes its colours from the shared tokens (`vendor/songnotes-theme`, an identical copy of the drum machine's `songnotes-theme` crate with its contrast tests, written by the drum machine's `scripts/theme/sync.sh`): near-black ink, cobalt for what is on, hot magenta for recording, electric yellow for picked ports and warnings, jade meters and live links, ink text on the bright fills. Nothing moved and nothing behaves differently. The title bar draws the logo slot, `branding/icon.svg` (a working loop-ring-and-note logo until m3talsmith picks one).

- Every shown value is editable (B). A source's trim takes typing (click, type ms with a sign, Enter; held to ±1000 ms), beside − + 0. The tempo in the toolbar takes typing too, and is sent to the host as `Control::Tempo` (held to 20 to 400 BPM). Escape or a click elsewhere cancels. Core: `Action::{BeginTyping, TypingKey, CancelTyping, TypeValue}`, `Typed::{Trim, Tempo}`, `DeskView::typing`, `MAX_TRIM_MS`, `MIN_BPM`, `MAX_BPM`, `number_text`. Latency and link readouts stay read-only (they are measured). The virtual-display harness checks the typed trim, the cancel and the typed tempo, and reads the window's environment at start.

- The monitor window (`desktop/`, binary `monitor`): sources with meters, latency readouts, arm and trim; Start and Stop for the session; Record on the bar; Export re-aligned.

- Record on a bar: the monitor follows the session transport, can ask the host to start, and starts a take on the next bar. The `take` example records stage apps over the network and checks the take (mix re-render, device-output offsets, trims).

- The monitor on a router: sources from stage apps (remote or local) with meters, a mix to listen to, and takes with stems, device outputs and the mix as heard, latency records, trims and re-aligned export.

- Talkback (C6): a talkback stream is a `Talkback` source that starts disarmed and is never in the mix; hearing one needs `mic.listen`, arming it needs `mic.record` (the speaker's consent), and a take with an armed voice checks `mic.record` again. songnotes 0.9, audio-record 0.2.
- Collab gates (C5): `collab` gates listening (`stream.subscribe`, for `add_source_in`) and takes (`stream.record`, for `start_in`, which waits for the owners' consent) through weirdnet-songnotes `Stage`. While the collab app is closed, the stored host-signed certificate decides. A refusal carries the reasons and an Open in Collab link.
