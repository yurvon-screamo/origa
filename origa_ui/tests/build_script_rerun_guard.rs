//! Cache guard for the `origa_ui` build script (task 20261109020526-ej6jeho).
//!
//! `cargo:rerun-if-changed` on a path that does not exist makes cargo re-dirty
//! the build script on EVERY invocation (observed on cargo 1.98: `Dirty
//! origa_ui: the file ../cdn/fonts is missing`). The whole crate then
//! recompiles on every build in any checkout without the seeded corpus —
//! fresh worktrees, CI lint/test checkouts. The fix guards the font and
//! well_known_set watch prints behind `is_dir` checks; this suite pins
//! the emitted directives against the resolved corpus state (the corpus-root
//! mirror of build.rs `cdn_dir`: `$ORIGA_CDN_DIR` override, else
//! `~/origa-cdn`) so a regression fails instead of silently costing
//! ~30 s per build.
//!
//! The directives are read from the freshest cached build-script output in
//! the current cargo profile, in both build-dir layouts (cargo 1.100 changed
//! the layout). A missing output is a loud failure, never a silent skip:
//! `cargo test` compiles `origa_ui` before this suite runs, so the output
//! must exist. Env switches re-run the script and rewrite the output, which
//! the `env_watches_declared_for_read_env_vars` pin covers.
//!
//! The pins compare the LAST build script run against the current corpus
//! state: adding corpus files without a build in between leaves a stale
//! output — rebuild before judging a red pin in that situation.

#![cfg(not(target_arch = "wasm32"))]
// std::fs does not exist on wasm32 (wasm-pack compiles this suite too)
// std::fs does not exist on wasm32 (wasm-pack compiles this suite too)

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[path = "support/build_script_artifacts.rs"]
mod artifacts;

use artifacts::script_output_content;

/// Corpus root mirror of build.rs `cdn_dir` (the build script cannot import
/// the crate): `$ORIGA_CDN_DIR` override first (empty counts as unset), then
/// `~/origa-cdn` (HOME, then USERPROFILE).
fn cdn_corpus_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("ORIGA_CDN_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()));
    match home {
        Some(home) => PathBuf::from(home).join("origa-cdn"),
        None => PathBuf::from("origa-cdn"),
    }
}

fn cdn_fonts_dir() -> PathBuf {
    cdn_corpus_root().join("fonts")
}

fn cdn_well_known_set_dir() -> PathBuf {
    cdn_corpus_root().join("well_known_set")
}

/// The directive prefix of a `cargo:rerun-if-changed` line, as a path.
fn watch_path(line: &str) -> Option<&std::path::Path> {
    line.strip_prefix("cargo:rerun-if-changed=")
        .map(std::path::Path::new)
}

/// The font watch must point exactly at the resolved fonts source: emitted
/// with that path when the source exists (font changes invalidate the cache),
/// absent when it does not (a watch on a missing path re-dirties the build
/// script on every cargo run). Paths compare by components, not by display
/// strings: `display()` prints platform separators (`\fonts` on a native
/// Windows host), and a `cdn/fonts` substring once made this test reject the
/// healthy corpus workflow — a custom `ORIGA_CDN_DIR` (`/mnt/corpus/fonts`)
/// does not even contain that substring (task 20261110041750-4bs23o3).
#[test]
fn font_watch_matches_fonts_source_state() {
    let content = script_output_content();
    // The font watch lines point at a path named `fonts` (registry + staging
    // print the same resolved dir); every other watch targets a file or a
    // different directory.
    let watched = content
        .lines()
        .map(str::trim)
        .filter_map(watch_path)
        .find(|path| path.file_name() == Some(OsStr::new("fonts")));
    let fonts_dir = cdn_fonts_dir();
    if fonts_dir.is_dir() {
        assert!(
            watched == Some(fonts_dir.as_path()),
            "build script output watches {watched:?} but the resolved fonts source \
             is `{}` — the watch must follow ORIGA_CDN_DIR with the ~/origa-cdn \
             fallback (cdn_dir in origa_ui/build.rs), otherwise font updates may \
             not invalidate the origa_ui cache",
            fonts_dir.display()
        );
    } else {
        assert!(
            watched.is_none(),
            "build script output watches the missing fonts source ({watched:?}) — \
             cargo re-dirties the build script on every invocation and origa_ui \
             recompiles on every build in checkouts without the fonts assets; the \
             watch print must stay guarded by is_dir (task 20261109020526-ej6jeho)"
        );
    }
}

/// Generator input contract mirrored from the watch list in
/// `generate_well_known_meta` (`origa_ui/build.rs`). Change both together:
/// the guard compares exact path sets, so a new child kind must be declared
/// here as well as watched by the build script.
const WELL_KNOWN_CHILDREN: [&str; 15] = [
    "jlpt_n5.json",
    "jlpt_n4.json",
    "jlpt_n3.json",
    "jlpt_n2.json",
    "jlpt_n1.json",
    "migii",
    "minna_n5",
    "minna_n4",
    "minna_n3",
    "minna_n2",
    "spy_family",
    "duolingo",
    "irodori_nyuumon",
    "irodori_shokyuu1",
    "irodori_shokyuu2",
];

/// Child name of a watched path under a `well_known_set` directory. Component
/// comparison, not a substring: a custom `ORIGA_CDN_DIR` (`/mnt/corpus/fonts`)
/// need not contain that substring (task 20261110041750-4bs23o3).
fn well_known_child(path: &Path) -> Option<&OsStr> {
    let mut inside = false;
    for component in path.components() {
        if component.as_os_str() == OsStr::new("well_known_set") {
            inside = true;
        } else if inside {
            return Some(component.as_os_str());
        }
    }
    None
}

fn watched_well_known_children(content: &str) -> BTreeSet<String> {
    content
        .lines()
        .map(str::trim)
        .filter_map(watch_path)
        .filter_map(well_known_child)
        .map(|child| child.to_string_lossy().into_owned())
        .collect()
}

fn expected_well_known_children(base_dir: &Path) -> BTreeSet<String> {
    let mut expected: BTreeSet<String> = WELL_KNOWN_CHILDREN
        .iter()
        .filter(|child| base_dir.join(child).exists())
        .map(|child| (*child).to_owned())
        .collect();
    // Origa step sets (uwuwu#3164): flat `step_*.json` files beside the
    // output, watched per file by `collect_step_metas` in build.rs.
    if let Ok(entries) = std::fs::read_dir(base_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("step_") && name.ends_with(".json") {
                expected.insert(name);
            }
        }
    }
    expected
}

fn set_difference<'a>(
    actual: &'a BTreeSet<String>,
    expected: &'a BTreeSet<String>,
) -> (Vec<&'a str>, Vec<&'a str>) {
    (
        actual.difference(expected).map(String::as_str).collect(),
        expected.difference(actual).map(String::as_str).collect(),
    )
}

/// The corpus watches must match the actual corpus state child by child:
/// present input -> watch emitted (corpus updates invalidate the cache);
/// absent input -> no watch (a watch on a missing path re-dirties the build
/// script on every cargo run). Counting watches only proved that something
/// was watched, so a wrong path, an extra watch or a dropped single child
/// stayed green. The generated `well_known_sets_meta.json` is output, not an
/// input; watching the base dir would create an ever-dirty loop (build.rs
/// writes into it), so both are red here.
#[test]
fn well_known_watches_match_the_corpus_child_set() {
    let content = script_output_content();
    let base_dir = cdn_well_known_set_dir();
    let watched = watched_well_known_children(&content);
    let expected = expected_well_known_children(&base_dir);
    let (extra, missing) = set_difference(&watched, &expected);
    let base_dir_watched = content
        .lines()
        .map(str::trim)
        .filter_map(watch_path)
        .any(|path| path.file_name() == Some(OsStr::new("well_known_set")));

    assert!(
        extra.is_empty() && missing.is_empty() && !base_dir_watched,
        "build script watches well_known_set children {watched:?}, expected {expected:?} \
         for `{}`; extra watches: {extra:?}, missing watches: {missing:?}, base-dir watch: \
         {base_dir_watched}. Inputs must be watched child by child (corpus updates \
         invalidate the cache), while absent inputs and the generated output must not \
         be watched (they re-dirty cargo on every invocation). See \
         generate_well_known_meta in origa_ui/build.rs",
        base_dir.display()
    );
}

#[cfg(test)]
mod watch_set_tests {
    use super::{set_difference, watched_well_known_children};
    use rstest::rstest;
    use std::collections::BTreeSet;

    #[rstest]
    #[case::all_children(
        "cargo:rerun-if-changed=/corpus/well_known_set/jlpt_n5.json\n\
         cargo:rerun-if-changed=/corpus/well_known_set/duolingo",
        &["duolingo", "jlpt_n5.json"]
    )]
    #[case::no_watches("cargo:rerun-if-changed=/corpus/fonts", &[])]
    #[case::custom_corpus_root(
        "cargo:rerun-if-changed=/mnt/corpus/well_known_set/migii",
        &["migii"]
    )]
    fn watched_children_are_parsed_by_components(#[case] content: &str, #[case] expected: &[&str]) {
        let watched = watched_well_known_children(content);
        let expected: BTreeSet<String> = expected.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(watched, expected);
    }

    #[test]
    fn set_difference_reports_both_wrong_and_missing_watches() {
        // Arrange
        let actual: BTreeSet<String> = ["jlpt_n5.json", "wrong_child"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let expected: BTreeSet<String> = ["jlpt_n5.json", "migii"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();

        // Act
        let (extra, missing) = set_difference(&actual, &expected);

        // Assert
        assert_eq!(extra, vec!["wrong_child"]);
        assert_eq!(missing, vec!["migii"]);
    }
}

/// Env watches are the invalidation contract for the values build.rs reads:
/// every `option_env!`/`env!` value it emits (ADR-024) plus the corpus
/// resolver inputs (`ORIGA_CDN_DIR`, `HOME`, `USERPROFILE`) whose resolution
/// picks the font source and corpus watches. Losing an emitted-value watch
/// silently bakes a stale URL into the wasm bundle after an env change — the
/// failure mode this task originally investigated (turned out the directives
/// were all in place; this pins that they stay that way). `ORIGA_CDN_DIR`
/// joined the list with the font-source wiring (task 20261110041750-4bs23o3):
/// losing its directive silently bakes a stale font registry. `HOME`/
/// `USERPROFILE` are the resolver's fallback inputs (uwuwu#2729): losing
/// either leaves the corpus path and font staging stale after a home change.
#[test]
fn env_watches_declared_for_read_env_vars() {
    let content = script_output_content();
    for var in [
        "HOME",
        "ORIGA_CDN_BASE_URL",
        "ORIGA_CDN_DIR",
        "ORIGA_CDN_REGION",
        "ORIGA_COMMIT",
        "ORIGA_BUILD_DATE",
        "ORIGA_PUBLIC_BASE_URL",
        "ORIGA_VERSION",
        "SENTRY_DSN",
        "SENTRY_ENVIRONMENT",
        "TRAILBASE_URL",
        "UMAMI_DISABLED",
        "UMAMI_WEBSITE_ID",
        "USERPROFILE",
    ] {
        let expected = format!("cargo:rerun-if-env-changed={var}");
        assert!(
            content.lines().any(|line| line.trim() == expected),
            "build script output is missing `{expected}` — env changes no longer \
             invalidate origa_ui and a stale value stays baked into the wasm bundle; \
             see the rerun-if-env-changed block in origa_ui/build.rs"
        );
    }
}
