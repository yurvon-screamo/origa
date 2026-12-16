//! Pin for the `origa/build.rs` corpus resolver (uwuwu#2570 review): the
//! build script cannot import the crate, so it includes
//! `origa/build_corpus.rs` verbatim — this suite includes the same file,
//! so a regression in the build-mirror logic (empty HOME masking a set
//! USERPROFILE) reddens CI instead of passing silently.

// The included file carries its own `use` items (OsStr, PathBuf).
include!("../build_corpus.rs");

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
fn home_is_the_default_location() {
    assert_eq!(
        resolve(None, Some("/home/tester"), Some("C:\\Users\\tester")),
        PathBuf::from("/home/tester").join("origa-cdn")
    );
}
