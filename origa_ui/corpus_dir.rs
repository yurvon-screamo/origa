//! Local corpus root resolution, shared by `origa_ui/build.rs` (through
//! `build_config.rs`) and the `origa-stage-fonts` binary.

use std::ffi::OsStr;
use std::path::PathBuf;

/// Local CDN corpus root (uwuwu#2570 review pin): mirrors
/// `origa::corpus::cdn_dir` — `$ORIGA_CDN_DIR` override first, then
/// `~/origa-cdn` (`HOME`, then `USERPROFILE`); an empty value counts as
/// unset at every level (ADR-024), and with no home at all the relative
/// `origa-cdn` keeps resolution total. Pure: env reads live in
/// `build.rs::cdn_dir`, so the empty-HOME cells are unit-pinned by
/// `corpus_dir_tests` below. (The rerun guard keeps its own mirror and
/// pins only the current-env watch agreement, not these cells.)
pub fn resolve_corpus_dir(
    explicit: Option<&OsStr>,
    home: Option<&OsStr>,
    userprofile: Option<&OsStr>,
) -> PathBuf {
    if let Some(dir) = explicit.filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = home
        .filter(|value| !value.is_empty())
        .or_else(|| userprofile.filter(|value| !value.is_empty()));
    match home {
        Some(home) => PathBuf::from(home).join("origa-cdn"),
        None => PathBuf::from("origa-cdn"),
    }
}

#[cfg(test)]
mod corpus_dir_tests {
    use super::resolve_corpus_dir;
    use std::ffi::OsStr;
    use std::path::PathBuf;

    fn resolve(explicit: Option<&str>, home: Option<&str>, userprofile: Option<&str>) -> PathBuf {
        resolve_corpus_dir(
            explicit.map(OsStr::new),
            home.map(OsStr::new),
            userprofile.map(OsStr::new),
        )
    }

    #[test]
    fn explicit_env_override_wins_over_home() {
        assert_eq!(
            resolve(Some("/data/origa-cdn"), Some("/home/tester"), None),
            PathBuf::from("/data/origa-cdn")
        );
    }

    #[test]
    fn empty_home_falls_through_to_userprofile() {
        assert_eq!(
            resolve(None, Some(""), Some("C:\\Users\\tester")),
            PathBuf::from("C:\\Users\\tester").join("origa-cdn")
        );
    }

    #[test]
    fn empty_home_and_empty_userprofile_fall_back_to_a_relative_path() {
        assert_eq!(
            resolve(None, Some(""), Some("")),
            PathBuf::from("origa-cdn")
        );
    }

    #[test]
    fn missing_home_falls_back_to_a_relative_path() {
        assert_eq!(resolve(None, None, None), PathBuf::from("origa-cdn"));
    }

    #[test]
    fn home_wins_over_userprofile() {
        assert_eq!(
            resolve(None, Some("/home/tester"), Some("C:\\Users\\tester")),
            PathBuf::from("/home/tester").join("origa-cdn")
        );
    }

    #[test]
    fn whitespace_home_is_not_empty() {
        assert_eq!(
            resolve(None, Some(" "), Some("C:\\Users\\tester")),
            PathBuf::from(" ").join("origa-cdn")
        );
    }

    #[test]
    fn userprofile_backs_up_when_home_is_unset() {
        assert_eq!(
            resolve(None, None, Some("C:\\Users\\tester")),
            PathBuf::from("C:\\Users\\tester").join("origa-cdn")
        );
    }
}
