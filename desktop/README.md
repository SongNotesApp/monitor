# SongNotes monitor: desktop window

The GPUI shell over `monitor-core` (`monitor_core::desk` holds the state and the rules; this crate only draws them and
forwards clicks). Linux only for now (Wayland and X11).

```sh
cargo build --manifest-path desktop/Cargo.toml
monitor --transport /tmp/tl --live dm1=/tmp/dm1-link:dm1/out --live dm2=/tmp/dm2-link:dm2/out:device --register /tmp/dm-allow --align 80
```

`monitor --help` lists the arguments; the top of `src/main.rs` lists the environment variables.

## Why its own workspace

GPUI needs system packages (Wayland, xkbcommon, xcb, fontconfig, Vulkan headers) that the CI runner does not have. The root
workspace and its CI build without them. Until CI installs them, check this crate by hand before committing:

```sh
cd desktop && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
scripts/virtual/run-monitor.sh /tmp/monitor-check   # from the repo root: a virtual display only
```

The CI steps that would build it (they need a push with the `workflow` scope) are the drum machine's: free the runner's disk,
`apt-get install libasound2-dev libpipewire-0.3-dev libspa-0.2-dev clang libclang-dev pkg-config libwayland-dev libxkbcommon-dev
libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev libfontconfig-dev libvulkan-dev ffmpeg`, line-table debug info, and
then the same fmt, build, clippy and test commands with `--manifest-path desktop/Cargo.toml`.

`vendor/` holds one patched crate so GPUI and weirdnet-net share a lock file (see `vendor/README.md`).
