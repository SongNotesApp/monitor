# SongNotes monitor

A monitor for [SongNotes](https://songnotes.weirdbrains.com) sessions, by [Weird Brains](https://weirdbrains.com): inputs with meters and latency readouts, stem and mix recording on the bar, and transport. A GPUI desktop app for Linux.

Homepage: <https://songnotes.weirdbrains.com>

## Install

Download from the [latest release](https://github.com/SongNotesApp/monitor/releases/latest). Each release has a `SHA256SUMS` file and a gpg signature (`.sig`) next to each package, made with the Weird Brains package key `E05FF9A93D096A3B2EC58E59EBB13A175E6D2B42`: `gpg --verify FILE.sig FILE`.

- **Debian, Ubuntu:** `sudo apt install ./songnotes-monitor_VERSION-1_amd64.deb`
- **Fedora, Red Hat:** `sudo dnf install ./songnotes-monitor-VERSION-1.x86_64.rpm`
- **Arch:** `songnotes-monitor-bin` from [TAUR](https://pkg.taur.weirdbrains.com): `yay --aururl https://pkg.taur.weirdbrains.com --aurrpcurl 'https://pkg.taur.weirdbrains.com/rpc?' -S songnotes-monitor-bin`, or `sudo pacman -U songnotes-monitor-VERSION-1-x86_64.pkg.tar.zst`
- **Nix:** `nix run github:SongNotesApp/monitor`
- **Any Linux, no root:** unpack `monitor-VERSION-x86_64-unknown-linux-gnu.tar.gz` and run `./install.sh` (installs under `~/.local`; `./install.sh --uninstall` removes it).

Each Linux package comes in two forms: `songnotes-monitor` (with the desktop entry and icons) and `songnotes-monitor-standalone` (the binary only). The binary is `songnotes-monitor`.

## Layout

- `crates/monitor-core`: all behaviour (sources, meters, takes, export); no UI and no platform code.
- `desktop/`: the GPUI window (binary `monitor`), its own workspace. See `desktop/README.md`.
- `scripts/virtual`: GUI checks that run only in a virtual display.

## Run from source

```sh
cargo run --manifest-path desktop/Cargo.toml
```

## Build

```sh
cargo build --workspace
cargo test --workspace
```

Packaging and releases: [docs/packaging.md](docs/packaging.md).

Licensed under BSD-3-Clause, copyright Weird Brains LLC. See `LICENSE`.
