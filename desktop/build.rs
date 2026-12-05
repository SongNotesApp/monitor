//! The build stamp the app shows: `SONGNOTES_VERSION_LABEL` (the small header text, `v1.0.1 · 1a2b3c4`),
//! `SONGNOTES_VERSION_LONG` (`--version`, `1.0.1 (1a2b3c4)`) and `SONGNOTES_VERSION_ABOUT` (the About tooltip).
//!
//! The short commit hash comes from `SONGNOTES_GIT_HASH` when it is set, else from git, but only when this crate's own
//! Cargo.toml is tracked by the repository around it: a source tarball (no `.git`, no git, or unpacked inside some
//! other repository such as a packaging checkout) gets the plain version. `-dirty` marks tracked files changed since
//! the commit; `dev` marks a debug build.
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    let dev = std::env::var("PROFILE").is_ok_and(|p| p == "debug");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SONGNOTES_GIT_HASH");
    let given = std::env::var("SONGNOTES_GIT_HASH").ok().map(|h| h.trim().chars().take(7).collect::<String>()).filter(|h| !h.is_empty());
    let (hash, dirty) = match given {
        Some(h) => (Some(h), false),
        None => from_git(&dir),
    };
    let (label, long, about) = stamp(&version, hash.as_deref(), dirty, dev);
    println!("cargo:rustc-env=SONGNOTES_VERSION_LABEL={label}");
    println!("cargo:rustc-env=SONGNOTES_VERSION_LONG={long}");
    println!("cargo:rustc-env=SONGNOTES_VERSION_ABOUT={about}");
}

/// (header label, `--version` text, About text) for a version, its short hash if known, and the dirty and dev marks.
pub fn stamp(version: &str, hash: Option<&str>, dirty: bool, dev: bool) -> (String, String, String) {
    let build = hash.map(|h| if dirty { format!("{h}-dirty") } else { h.to_string() });
    let mut label = format!("v{version}");
    let mut marks = Vec::new();
    let mut about = version.to_string();
    match &build {
        Some(b) => {
            label.push_str(&format!(" · {b}"));
            marks.push(b.clone());
            about.push_str(&format!(" · build {}", hash.unwrap_or_default()));
            if dirty {
                about.push_str(" with uncommitted changes");
            }
        }
        None => about.push_str(" · built from a source archive (no commit hash)"),
    }
    if dev {
        label.push_str(" · dev");
        marks.push("dev build".into());
        about.push_str(" · dev (debug) build");
    }
    let long = if marks.is_empty() { version.to_string() } else { format!("{version} ({})", marks.join(", ")) };
    (label, long, about)
}

/// The short hash and whether tracked files changed, when this crate is part of the git checkout it sits in.
pub fn from_git(dir: &Path) -> (Option<String>, bool) {
    if git(dir, &["ls-files", "--error-unmatch", "Cargo.toml"]).is_none() {
        return (None, false);
    }
    let Some(hash) = git(dir, &["rev-parse", "--short=7", "HEAD"]) else { return (None, false) };
    let dirty = git(dir, &["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    // a new commit, a checkout, a stage, or an edit under src or crates/ stamps again
    let mut watch = vec!["HEAD".to_string(), "index".into(), "packed-refs".into()];
    watch.extend(git(dir, &["symbolic-ref", "-q", "HEAD"]));
    for name in watch {
        if let Some(path) = git(dir, &["rev-parse", "--git-path", &name]).map(|p| dir.join(p)).filter(|p| p.exists()) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let top = git(dir, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    for path in [Some(dir.join("src")), top.map(|t| t.join("crates"))].into_iter().flatten().filter(|p| p.exists()) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    (Some(hash), dirty)
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("--no-optional-locks").arg("-C").arg(dir).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
