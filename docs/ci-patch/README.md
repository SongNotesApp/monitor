# CI patch: build and lint the desktop shell

The GPUI desktop shell lives in its own workspace (`desktop/`, with its own `Cargo.lock`), so the `check` job in
`.github/workflows/ci.yml` never builds it. This folder holds a ready-to-push change that adds a second job, `desktop`,
which runs in `desktop/` on its own runner:

1. frees runner disk space and installs the GPUI and audio system packages (the same list as the drum machine's CI);
2. `cargo fmt --check`
3. `cargo clippy --all-targets --locked -- -D warnings`
4. `cargo build --locked`

It is kept here as a patch because pushing a workflow file needs a token with the `workflow` scope; the token
that wrote this does not have it.

## Files

- `0001-CI-format-lint-and-build-the-GPUI-desktop-shell-desk.patch`: the change as a commit (`git am`).
- `ci.yml`: the whole workflow after the change, if you would rather copy it over.

## Apply and push

From the repository root, on an up-to-date `main`:

```sh
git am docs/ci-patch/0001-CI-format-lint-and-build-the-GPUI-desktop-shell-desk.patch
git push
```

Or, without the commit message from the patch:

```sh
cp docs/ci-patch/ci.yml .github/workflows/ci.yml
git commit -am "CI: format, lint and build the GPUI desktop shell (desktop/) in its own job"
git push
```

## Check locally first

```sh
cd desktop
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked
```

After it lands, this folder can be deleted.
