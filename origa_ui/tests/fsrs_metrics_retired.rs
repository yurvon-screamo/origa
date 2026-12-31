//! Regression pin for the FsrsMetrics retirement (uwuwu#2648, audit
//! #2564 phase 3, slice S1): the component, its `.fsrs-*` CSS, the
//! `fsrs_*` locale keys and the e2e consumers (`detailFsrs`,
//! `wordDetailFsrs`, `expectReadableScales`) left the tree together. A
//! partial revert that resurrects any of them fails here instead of
//! quietly painting the scales back onto a card or leaving a dead
//! selector in the e2e contour.

#![cfg(not(target_arch = "wasm32"))]
// std::fs does not exist on wasm32
// std::fs does not exist on wasm32

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::fs;
use std::path::{Path, PathBuf};

/// Class identifiers shared by the UI crate and its e2e contour. Plain
/// "FSRS" is deliberately not a token: the algorithm lives on in lesson
/// comments and schedule code.
const CLASS_TOKENS: &[&str] = &[
    "FsrsMetrics",
    "fsrs-label",
    "fsrs-bar",
    ".fsrs-",
    "detailFsrs",
    "wordDetailFsrs",
    "expectReadableScales",
];

/// Locale keys carried the prefix (`fsrs_next_review`, `fsrs_stability`,
/// ...). Any `"fsrs_` string in the four catalogs trips the pin on purpose:
/// a new `fsrs_*` key means turning this token into a list of exact retired
/// keys, here and at the call site below. A plain Rust identifier such as
/// `fsrs_params` in the UI crate does not trip the class tokens.
const LOCALE_KEY_TOKEN: &str = "\"fsrs_";

/// Directories under `end2end/` that are generated or hold binary
/// artifacts, not hand-written consumers.
const E2E_SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".features-gen",
    "test-results",
    "documentation",
    "blob-report",
    "playwright-report",
];

fn manifest_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Walk `dir` loudly: an unreadable directory or entry is a test failure,
/// never a silent empty scan.
fn collect(dir: &Path, exts: &[&str], skip_dirs: &[&str], out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|err| panic!("scan root {dir:?} is unreadable: {err}"));
    for entry in entries {
        let entry =
            entry.unwrap_or_else(|err| panic!("scan entry under {dir:?} is unreadable: {err}"));
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if skip_dirs.contains(&name.as_ref()) {
                continue;
            }
            collect(&path, exts, skip_dirs, out);
        } else if exts.iter().any(|ext| name.ends_with(ext)) {
            out.push(path);
        }
    }
}

fn read_scanned(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("scanned file {path:?} is unreadable: {err}"))
}

fn hits_in(files: &[PathBuf], root: &Path, tokens: &[&str]) -> Vec<(String, String)> {
    let mut hits = Vec::new();
    for file in files {
        let content = read_scanned(file);
        let shown = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned();
        for token in tokens {
            if content.contains(token) {
                hits.push((shown.clone(), (*token).to_string()));
            }
        }
    }
    hits
}

#[test]
fn fsrs_metrics_class_is_fully_retired() {
    let root = manifest_root();
    let src_dir = root.join("src");
    let css = root.join("input.css");
    let locales_dir = root.join("locales");
    let e2e_dir = root.join("../end2end");
    for required in [&src_dir, &css, &locales_dir, &e2e_dir] {
        assert!(
            required.exists(),
            "required scan root {required:?} is missing — the grep pin must not silently shrink"
        );
    }

    // Lower bounds on the collected sets: a walker that stopped finding
    // files (renamed tree, broken walk) fails before judging emptiness.
    let mut src_files = Vec::new();
    collect(&src_dir, &[".rs"], &[], &mut src_files);
    assert!(
        src_files.len() >= 100,
        "src walk collected only {} Rust files — walker or tree layout broke",
        src_files.len()
    );
    src_files.push(css);

    let mut locale_files = Vec::new();
    collect(&locales_dir, &[".json"], &[], &mut locale_files);
    assert_eq!(
        locale_files.len(),
        4,
        "locales must be exactly the four shipped catalogs, got: {locale_files:?}"
    );

    let mut e2e_files = Vec::new();
    collect(
        &e2e_dir,
        &[".ts", ".js", ".feature", ".json"],
        E2E_SKIP_DIRS,
        &mut e2e_files,
    );
    assert!(
        e2e_files.len() >= 50,
        "end2end walk collected only {} files — walker or tree layout broke",
        e2e_files.len()
    );

    let src_hits = hits_in(&src_files, &root, CLASS_TOKENS);
    assert!(
        src_hits.is_empty(),
        "FsrsMetrics was retired with its CSS and consumers (uwuwu#2648); \
         UI leftovers: {src_hits:?}"
    );

    let locale_hits = hits_in(&locale_files, &root, &[LOCALE_KEY_TOKEN]);
    assert!(
        locale_hits.is_empty(),
        "fsrs_* locale keys were retired (uwuwu#2648); leftovers: {locale_hits:?}"
    );

    let e2e_hits = hits_in(&e2e_files, &root, CLASS_TOKENS);
    assert!(
        e2e_hits.is_empty(),
        "FsrsMetrics was retired with its e2e consumers (uwuwu#2648); \
         e2e leftovers: {e2e_hits:?}"
    );
}
