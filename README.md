# SongNotes monitor

A small monitor for SongNotes sessions: inputs, meters, stem and mix recording with latency records, and transport. Part of [SongNotes](https://github.com/SongNotesApp), by [Weird Brains](https://weirdbrains.com).

## Layout

- `crates/monitor-core`: all behaviour; no UI and no platform code.

Status: the core has a meter per source and a take recorder over [weirdnet-audio-record](https://crates.io/crates/weirdnet-audio-record). The window (`desktop/`, binary `monitor`) follows the session transport. Its toolbar has Start, Stop, the position and a tempo you can type (asked of the host), plus Record on the bar and Export re-aligned. Each source card has a meter, a latency readout, Arm, and a trim you can type in ms (with − + 0).
