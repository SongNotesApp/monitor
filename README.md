# SongNotes monitor

A small monitor for SongNotes sessions: inputs, meters, stem and mix recording with latency records, and transport. Part of [SongNotes](https://github.com/SongNotesApp), by [Weird Brains](https://weirdbrains.com).

## Layout

- `crates/monitor-core`: all behaviour; no UI and no platform code.

Status: the core has a meter per source and a take recorder over [weirdnet-audio-record](https://crates.io/crates/weirdnet-audio-record). The GPUI window, the session clock follower and routing from the controller come later (plan phase S1b).
