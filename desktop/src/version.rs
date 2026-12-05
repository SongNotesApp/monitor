//! The version this build shows, stamped by build.rs: the small header label, the About tooltip and `--version`.
//! A git checkout adds the short commit hash (`-dirty` with uncommitted changes) and a debug build adds `dev`; a build
//! from a source archive shows the plain version.

/// The header label: `v1.0.1 · 1a2b3c4`, `v1.0.1 · 1a2b3c4-dirty · dev`, or `v1.0.1` from a source archive.
pub const LABEL: &str = env!("SONGNOTES_VERSION_LABEL");
/// What `--version` prints after the name: `1.0.1 (1a2b3c4)`, or `1.0.1`.
pub const LONG: &str = env!("SONGNOTES_VERSION_LONG");
/// The About tooltip after the app's name: `1.0.1 · build 1a2b3c4 with uncommitted changes · dev (debug) build`.
pub const ABOUT: &str = env!("SONGNOTES_VERSION_ABOUT");

#[cfg(test)]
#[allow(dead_code)]
#[path = "../build.rs"]
mod stamp;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    #[test]
    fn the_shown_version_is_the_cargo_version() {
        let v = env!("CARGO_PKG_VERSION");
        assert!(LABEL.starts_with(&format!("v{v}")), "{LABEL}");
        assert!(LONG.starts_with(v), "{LONG}");
        assert!(ABOUT.starts_with(v), "{ABOUT}");
    }

    #[test]
    fn a_clean_release_build_shows_the_version_and_hash() {
        let (label, long, about) = stamp::stamp("1.0.1", Some("1a2b3c4"), false, false);
        assert_eq!(label, "v1.0.1 · 1a2b3c4");
        assert_eq!(long, "1.0.1 (1a2b3c4)");
        assert_eq!(about, "1.0.1 · build 1a2b3c4");
    }

    #[test]
    fn a_dirty_dev_build_says_so() {
        let (label, long, about) = stamp::stamp("1.0.1", Some("1a2b3c4"), true, true);
        assert_eq!(label, "v1.0.1 · 1a2b3c4-dirty · dev");
        assert_eq!(long, "1.0.1 (1a2b3c4-dirty, dev build)");
        assert_eq!(about, "1.0.1 · build 1a2b3c4 with uncommitted changes · dev (debug) build");
    }

    #[test]
    fn a_build_from_a_source_archive_shows_the_plain_version() {
        let (label, long, about) = stamp::stamp("1.0.1", None, false, false);
        assert_eq!(label, "v1.0.1");
        assert_eq!(long, "1.0.1");
        assert_eq!(about, "1.0.1 · built from a source archive (no commit hash)");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("songnotes-version-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_unpacked_tarball_has_no_hash() {
        let dir = scratch("tarball");
        std::fs::write(dir.join("Cargo.toml"), "[package]\n").unwrap();
        assert_eq!(stamp::from_git(&dir), (None, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_tarball_unpacked_inside_another_repository_has_no_hash() {
        let repo = scratch("nested");
        if !Command::new("git").arg("init").arg("-q").arg(&repo).status().is_ok_and(|s| s.success()) {
            return; // no git here: from_git falls back the same way
        }
        let src = repo.join("src").join("app-1.0.1");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("Cargo.toml"), "[package]\n").unwrap();
        assert_eq!(stamp::from_git(&src), (None, false));
        std::fs::remove_dir_all(&repo).unwrap();
    }
}
