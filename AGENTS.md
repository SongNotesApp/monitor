# SongNotes monitor agents

The collective `AGENTS.md` in `WeirdBrains/agent-rules` is mandatory for this project and wins on conflict. Read it first. This file only adds
monitor rules.

- The plan lives in two Pages: "SongNotes drum machine: development plan" and "SongNotes collab app: plan". Keep decisions there in step with the code.
- `monitor-core` holds all behaviour and has no UI and no platform code. A GPUI desktop shell (when added) stays thin. GPUI is pinned to the same Zed
  revision as the drum machine.
- Platforms for now: Linux (Wayland first) and Android. Other platforms wait for the shareable milestone; never claim untested platforms work.
- Rust edition 2024, `rust-version` 1.99, licence BSD-3-Clause, copyright Weird Brains LLC. No app releases until m3talsmith asks.
- Never open a window on the live desktop. GUI runs happen only in a private virtual display with `env -i`, a private `XDG_RUNTIME_DIR` and no
  inherited `DISPLAY` or `WAYLAND_DISPLAY`; check `/proc/<pid>/environ` first. Audio only on a private null sink.
- Use published `weirdnet-*` crates as they are. Never modify a `weirdnet-*` crate from this repo; change it in its own repo and release it.
- On the dev box build with `CARGO_TARGET_DIR` on a scratch disk and clean `target/` afterwards.
- Before committing: `cargo fmt --check`, `cargo build`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
  When `desktop/` changed, also `cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings` (it is its own workspace and CI
  does not build it yet; see `desktop/README.md`), and run `scripts/virtual/run-monitor.sh` for anything the window does.
- Keep `HANDOFF.md` current: a dated entry for each finished part, newest first, in the same push.
