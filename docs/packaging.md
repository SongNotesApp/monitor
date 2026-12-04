# Packaging and releases

The Linux packages are built from the tagged source with `scripts/dist-linux.sh`, inside an Ubuntu 24.04 container
(`scripts/dist-linux-container.sh`) so the binary needs no newer glibc than 2.39 and runs on current Debian, Ubuntu, Fedora and Arch.
A binary built on a distribution with a newer glibc does not run on an older one.

```sh
export CARGO_TARGET_DIR=/path/to/scratch       # outside the checkout
export NFPM_DIR=/path/to/dir-with-nfpm          # nfpm 2.49.0, verified against its published sha256
scripts/dist-linux-container.sh                 # archives (tar.gz, zip), deb, rpm and Arch packages into dist/
scripts/package-smoke.sh                        # installs each package in a throwaway container and runs it
scripts/sign-dist.sh                            # a detached gpg signature (.sig) for every package and archive
```

Packages: `songnotes-monitor` (desktop entry and icons) and `songnotes-monitor-standalone` (the binary only), as deb, rpm and Arch `pkg.tar.zst`, plus
`monitor-VERSION-x86_64-unknown-linux-gnu.tar.gz` and `.zip` (with a user-level `install.sh`). nfpm configs are in `packaging/nfpm/`.
Every binary is smoke-tested with `--version` in each package. Build paths are remapped, so no build-machine path ends up in the binary.


## Release

```sh
scripts/weirdnet-release/run --dry-run "Title of the release"   # then without --dry-run
# build, smoke-test and sign dist/ from the tag (above), then:
scripts/weirdnet-release/run github VERSION                     # GitHub release with SHA256SUMS
scripts/weirdnet-release/run assets VERSION                     # every platform file is on the release
scripts/post-release.sh VERSION                                 # Arch recipe and packaging/nix/release.json
scripts/weirdnet-release/run taur VERSION --dry-run             # then without --dry-run
```

The Arch recipe (`packaging/arch/songnotes-monitor-bin`) installs the release archive; `flake.nix` and `packaging/nix` do the same for Nix.
