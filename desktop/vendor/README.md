# Vendored crates

## libp2p-swarm 0.48.0

An unchanged copy of [libp2p-swarm 0.48.0](https://crates.io/crates/libp2p-swarm/0.48.0) (MIT, by Parity Technologies and the libp2p contributors) with one edit in `Cargo.toml`: its wasm-only dependency `wasm-bindgen-futures = "=0.4.58"` is relaxed to `"0.4.58"`.

Why: the exact pin also pins `js-sys` to 0.3.85, while GPUI's `wgpu` needs `js-sys` 0.3.104 or later. Cargo resolves every target's dependencies, so weirdnet-net (through libp2p) and GPUI could not share one lock file even though this app never builds for wasm. The edit changes nothing on Linux or Android: the dependency is only compiled for `target_family = "wasm"`.

`desktop/Cargo.toml` applies it with `[patch.crates-io]`. Drop the copy when a libp2p-swarm release no longer pins `wasm-bindgen-futures` exactly.
