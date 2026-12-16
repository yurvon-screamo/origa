//! Local CDN corpus: location, skip-marker contract.
//!
//! The corpus is machine-local state, deliberately outside the repository:
//! every worktree on a machine shares one seeded copy instead of carrying a
//! private gitignored `cdn/`. The canonical location is `$ORIGA_CDN_DIR`,
//! falling back to `~/origa-cdn` (`HOME`, then `USERPROFILE`). Nothing in
//! the workspace reads repo-root `cdn/` anymore.
//!
//! Corpus gate shared by every corpus-reading fixture: locally, when the
//! corpus (or a corpus entry) is absent or drifts from its pin, the loader
//! emits the skip marker and the calling test bails out — an unseeded
//! machine stays green. In CI the corpus and its pin arrive through the
//! `cdn-download` artifact, so the same condition is a loud failure: a
//! green CI job must mean the invariant was checked. A present-but-broken
//! corpus stays a loud loader panic in both modes: a real seed bug must
//! not be masked. Seeding recipe: AGENTS.md → «Local corpus».

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static CORPUS_SKIP_REPORTED: AtomicBool = AtomicBool::new(false);

/// Root of the local CDN corpus: `$ORIGA_CDN_DIR` or `~/origa-cdn`.
pub fn cdn_dir() -> PathBuf {
    resolve_cdn_dir(
        std::env::var_os("ORIGA_CDN_DIR").as_deref(),
        std::env::var_os("HOME").as_deref(),
        std::env::var_os("USERPROFILE").as_deref(),
    )
}

/// Pure resolution core: explicit env override wins (empty string counts as
/// unset), then `HOME`, then `USERPROFILE`; with no home at all the relative
/// `origa-cdn` keeps resolution total — absence of that path then trips the
/// regular skip marker instead of panicking the resolver.
fn resolve_cdn_dir(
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

/// Emit the corpus-absent marker once per test process. A plain eprintln:
/// libtest captures the test thread's output, so in a default `cargo test`
/// run the marker surfaces only under `--nocapture` or in the report of a
/// failing test; the always-visible signal for an unseeded corpus is the
/// `cargo:warning` from `origa/build.rs`. Integration tests reach it through
/// [`corpus_available`], which adds the CI fail-loud decision.
fn print_corpus_skip_marker(what: &str, path: &Path) {
    if CORPUS_SKIP_REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    eprintln!(
        "[skip] {what}: local corpus not found at {}\n\
         Corpus-dependent tests are skipped. Seed it once: set $ORIGA_CDN_DIR \
         or seed ~/origa-cdn (AGENTS.md -> \"Local corpus\").",
        path.display()
    );
}

/// CI mode: the empty string counts as unset (ADR-024), so the corpus-less
/// regression step can neutralize the gate with `CI: ""` while CI proper
/// still fails loud on a missing corpus.
fn ci_mode() -> bool {
    ci_mode_from(std::env::var_os("CI").as_deref())
}

fn ci_mode_from(value: Option<&OsStr>) -> bool {
    value.is_some_and(|v| !v.is_empty())
}

enum CorpusEntryState {
    Available,
    Missing,
    Unreadable,
}

/// Directory probes are legal (several fixtures name a corpus directory);
/// a loader that expects a file panics on EISDIR after this gate. A file
/// that exists but cannot be opened is a seed bug, not an unseeded machine.
fn corpus_entry_state(path: &Path) -> CorpusEntryState {
    if path.is_dir() {
        return CorpusEntryState::Available;
    }
    if !path.exists() {
        return CorpusEntryState::Missing;
    }
    if std::fs::File::open(path).is_ok() {
        CorpusEntryState::Available
    } else {
        CorpusEntryState::Unreadable
    }
}

/// Availability gate for corpus-dependent tests: `true` only when the entry
/// is readable. Absent under CI is a hard failure — the artifact guarantees
/// the corpus, so a skip would hide an unverified invariant. Absent locally
/// emits the marker once and returns `false`. Present-but-unreadable panics
/// in both modes — a real seed bug must never degrade into a green skip.
pub fn corpus_available(what: &str, path: &Path) -> bool {
    corpus_available_with_ci(what, path, ci_mode())
}

/// Mode-injected core of [`corpus_available`] — keeps both branches testable
/// without mutating process-wide environment variables.
pub fn corpus_available_with_ci(what: &str, path: &Path, ci: bool) -> bool {
    match corpus_entry_state(path) {
        CorpusEntryState::Available => true,
        CorpusEntryState::Unreadable => panic!(
            "[fail] {what}: corpus entry is present but unreadable at {} — restore read permissions or reseed the corpus",
            path.display()
        ),
        CorpusEntryState::Missing => {
            if ci {
                panic!(
                    "[fail] {what}: corpus not found at {} — CI seeds it from the cdn-download artifact; check the artifact unpack and $ORIGA_CDN_DIR (AGENTS.md -> \"Local corpus\")",
                    path.display()
                );
            }
            print_corpus_skip_marker(what, path);
            false
        },
    }
}

/// Pin gate for a present corpus entry: `true` when `seen` equals `pinned`.
/// A drift under CI is a hard failure (the pin travels with the artifact in
/// the commit and must be bumped in the fixtures PR); locally it emits a
/// marker and returns `false` so the deploy window stays a legal skip.
pub fn corpus_pin_matches(what: &str, path: &Path, seen: &str, pinned: &str) -> bool {
    corpus_pin_matches_with_ci(what, path, seen, pinned, ci_mode())
}

/// Mode-injected core of [`corpus_pin_matches`].
pub fn corpus_pin_matches_with_ci(
    what: &str,
    path: &Path,
    seen: &str,
    pinned: &str,
    ci: bool,
) -> bool {
    if seen == pinned {
        return true;
    }
    let drift = format!(
        "{what}: corpus drift — {} sha256 {seen} != pinned {pinned}",
        path.display()
    );
    if ci {
        panic!(
            "[fail] {drift} — CI downloads the pinned corpus via cdn-download; bump the pin in the fixtures PR or fix the artifact"
        );
    }
    eprintln!(
        "[skip] {drift}; if the corpus deploy window is open, update the pin in the fixtures PR, otherwise refresh the local corpus"
    );
    false
}

/// Skip probe shared by every corpus-reading fixture: when the corpus entry
/// is absent, gate on CI and tell the caller to bail out locally. A file
/// that exists but cannot be opened panics here with its path; a directory
/// occupying a file path falls through to the loader, whose read panics with
/// the same path. Seed bugs are loud in both modes, never masked as skips.
#[cfg(test)]
pub(crate) fn corpus_absent(path: &Path, what: &str) -> bool {
    !corpus_available(what, path)
}

/// Install the five-dictionary fixture family, or early-return the calling
/// test when the local corpus is absent (marker already emitted by the
/// fixture). SudachiDict + vocabulary + kanji + radicals + grammar.
#[cfg(test)]
macro_rules! real_dictionaries_or_skip {
    () => {
        crate::test_support::init_real_dictionaries();
        if !crate::test_support::real_dictionaries_ready() {
            return;
        }
    };
}

/// Install the translation fixture, or early-return the calling test when
/// the local corpus is absent. Deliberately lighter than
/// [`real_dictionaries_or_skip!`]: the translation pipeline reads three
/// dictionaries (SudachiDict + vocabulary + grammar), never kanji/radicals
/// — the guard mirrors the fixture, not the whole family.
#[cfg(test)]
macro_rules! translation_dictionaries_or_skip {
    () => {
        crate::domain::tokenizer::translation::test_env::ensure_dictionaries();
        if !crate::domain::tokenizer::translation::test_env::translation_dictionaries_ready() {
            return;
        }
    };
}

#[cfg(test)]
pub(crate) use {real_dictionaries_or_skip, translation_dictionaries_or_skip};

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(explicit: Option<&str>, home: Option<&str>, userprofile: Option<&str>) -> PathBuf {
        resolve_cdn_dir(
            explicit.map(OsStr::new),
            home.map(OsStr::new),
            userprofile.map(OsStr::new),
        )
    }

    #[test]
    fn empty_ci_value_counts_as_unset() {
        assert!(!ci_mode_from(None));
        assert!(!ci_mode_from(Some(OsStr::new(""))));
        assert!(ci_mode_from(Some(OsStr::new("true"))));
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_corpus_file_panics_in_both_modes() {
        use std::os::unix::fs::PermissionsExt;

        // Root can open a mode-000 file, so the probe is meaningless there.
        let root = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|status| {
                status
                    .lines()
                    .find(|line| line.starts_with("Uid:"))
                    .and_then(|line| line.split_whitespace().nth(1))
                    .and_then(|uid| uid.parse::<u32>().ok())
            })
            .is_some_and(|uid| uid == 0);
        if root {
            return;
        }

        // Arrange: a corpus file exists but cannot be opened.
        let dir = tempfile::tempdir().expect("sandbox corpus dir");
        let path = dir.path().join("grammar_v3.json");
        std::fs::write(&path, b"{}").expect("sandbox corpus file");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000))
            .expect("mode change must succeed");

        // Act + Assert: both the local skip mode and CI must fail loudly.
        for ci in [false, true] {
            let panic = std::panic::catch_unwind(|| corpus_available_with_ci("probe", &path, ci))
                .expect_err("present-but-unreadable corpus must panic");
            let message = panic
                .downcast_ref::<String>()
                .expect("panic payload is a String");
            assert!(message.contains("[fail] probe: corpus entry is present but unreadable at "));
            assert!(message.contains(&path.display().to_string()));
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
            .expect("permission restore must succeed");
    }

    #[test]
    fn seeded_directory_is_an_available_corpus_probe() {
        // Arrange: several fixtures probe a corpus directory, not a file.
        let dir = tempfile::tempdir().expect("sandbox corpus dir");

        // Act + Assert: a readable directory stays a valid probe in both modes.
        assert!(corpus_available_with_ci("probe", dir.path(), false));
        assert!(corpus_available_with_ci("probe", dir.path(), true));
    }

    #[test]
    fn explicit_env_override_wins_over_home() {
        assert_eq!(
            resolve(Some("/data/origa-cdn"), Some("/home/tester"), None),
            PathBuf::from("/data/origa-cdn")
        );
    }

    #[test]
    fn empty_env_override_counts_as_unset() {
        assert_eq!(
            resolve(Some(""), Some("/home/tester"), None),
            PathBuf::from("/home/tester").join("origa-cdn")
        );
    }

    #[test]
    fn home_is_the_default_location() {
        assert_eq!(
            resolve(None, Some("/home/tester"), Some("C:\\Users\\tester")),
            PathBuf::from("/home/tester").join("origa-cdn")
        );
    }

    #[test]
    fn userprofile_backs_home_up_on_windows() {
        assert_eq!(
            resolve(None, None, Some("C:\\Users\\tester")),
            PathBuf::from("C:\\Users\\tester").join("origa-cdn")
        );
    }

    #[test]
    fn missing_home_falls_back_to_a_relative_path() {
        assert_eq!(resolve(None, None, None), PathBuf::from("origa-cdn"));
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
    fn whitespace_home_is_not_empty() {
        assert_eq!(
            resolve(None, Some(" "), Some("C:\\Users\\tester")),
            PathBuf::from(" ").join("origa-cdn")
        );
    }

    #[test]
    fn absent_corpus_entry_probes_as_skip_locally() {
        // Arrange: a corpus entry that does not exist (fresh machine, no seed).
        let missing =
            std::env::temp_dir().join(format!("origa-corpus-absent-probe-{}", std::process::id()));

        // Act + Assert: the probe reports absence so the caller bails out green.
        assert!(!corpus_available_with_ci("unit probe", &missing, false));
    }

    #[test]
    #[should_panic(expected = "[fail] unit probe: corpus not found at ")]
    fn absent_corpus_entry_fails_loud_in_ci() {
        // Arrange + Act + Assert: CI seeds the corpus through the artifact,
        // so a missing entry is a broken gate, not a green skip.
        let missing = std::env::temp_dir().join(format!(
            "origa-corpus-ci-absent-probe-{}",
            std::process::id()
        ));
        let _ = corpus_available_with_ci("unit probe", &missing, true);
    }

    #[test]
    fn present_corpus_entry_falls_through_to_loader() {
        // Arrange: a corpus entry that exists (seeded machine).
        let dir = tempfile::tempdir().expect("sandbox corpus dir");
        let present = dir.path().join("entry.json");
        std::fs::write(&present, b"{}").expect("sandbox corpus entry");

        // Act + Assert: the loader proceeds — a present-but-broken entry stays
        // a loud loader panic instead of being masked as a skip.
        assert!(corpus_available_with_ci("unit probe", &present, true));
    }

    #[test]
    fn matching_corpus_pin_passes_in_both_modes() {
        // Arrange: the pin matches the hash a corpus loader observed.
        let dir = tempfile::tempdir().expect("sandbox corpus dir");
        let corpus = dir.path().join("grammar.json");

        // Act + Assert: both the local skip window and the CI gate accept it.
        assert!(corpus_pin_matches_with_ci(
            "probe", &corpus, "abc", "abc", false
        ));
        assert!(corpus_pin_matches_with_ci(
            "probe", &corpus, "abc", "abc", true
        ));
    }

    #[test]
    fn drifted_corpus_pin_skips_locally_and_fails_in_ci() {
        // Arrange: a corpus hash that differs from the committed pin.
        let dir = tempfile::tempdir().expect("sandbox corpus dir");
        let corpus = dir.path().join("grammar.json");

        // Act + Assert: the deploy window stays a local skip; CI must not
        // hide the drift behind a green result.
        assert!(!corpus_pin_matches_with_ci(
            "probe", &corpus, "def", "abc", false
        ));
        let panic = std::panic::catch_unwind(|| {
            corpus_pin_matches_with_ci("probe", &corpus, "def", "abc", true)
        })
        .expect_err("CI drift must be fatal");
        let message = panic
            .downcast_ref::<String>()
            .expect("panic payload is a String");
        assert!(message.contains("[fail] probe: corpus drift"));
        assert!(message.contains("def"));
        assert!(message.contains("abc"));
    }
}
