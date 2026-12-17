//! Regression pin for the FsrsMetrics retirement (uwuwu#2648, audit
//! #2564 phase 3, slice S1): the component, its `.fsrs-*` CSS, the
//! `fsrs_*` locale keys and the e2e consumers (`detailFsrs`,
//! `wordDetailFsrs`, `expectReadableScales`, `cardInk`) left the tree
//! together. A partial revert that resurrects any of them fails here
//! instead of quietly painting the scales back onto a card or leaving a
//! dead selector in the e2e contour.

#![cfg(not(target_arch = "wasm32"))] // std::fs does not exist on wasm32

use std::fs;
use std::path::{Path, PathBuf};

/// Identifiers of the retired class. Plain "FSRS" is deliberately not a
/// token: the algorithm lives on in lesson comments and schedule code.
const TOKENS: &[&str] = &[
    "FsrsMetrics",
    "fsrs-label",
    "fsrs-bar",
    "fsrs_metrics",
    "fsrs-metrics",
    "fsrs_",
    ".fsrs-",
    "detailFsrs",
    "wordDetailFsrs",
    "expectReadableScales",
    "cardInk",
];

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

fn collect(dir: &Path, exts: &[&str], skip_dirs: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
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

fn scan_scoped_tree() -> Vec<(PathBuf, String, &'static str)> {
    let root = manifest_root();
    let mut files = Vec::new();

    // UI crate: every Rust source (test modules included — they must not
    // reference the retired identifiers either) and the shared CSS.
    let mut src_rs = Vec::new();
    collect(&root.join("src"), &[".rs"], &[], &mut src_rs);
    files.extend(src_rs);
    files.push(root.join("input.css"));
    let mut locales = Vec::new();
    collect(&root.join("locales"), &[".json"], &[], &mut locales);
    files.extend(locales);

    // E2E contour: page objects, BDD steps/features and screenshots
    // scenarios are hand-written consumers of the retired selectors.
    let mut e2e = Vec::new();
    collect(
        &root.join("../end2end"),
        &[".ts", ".js", ".feature", ".json"],
        E2E_SKIP_DIRS,
        &mut e2e,
    );
    files.extend(e2e);

    let mut hits = Vec::new();
    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        for token in TOKENS {
            if content.contains(token) {
                let shown = file
                    .strip_prefix(&root)
                    .unwrap_or(&file)
                    .to_string_lossy()
                    .into_owned();
                hits.push((file.clone(), shown, *token));
            }
        }
    }
    hits
}

#[test]
fn fsrs_metrics_class_is_fully_retired() {
    let hits = scan_scoped_tree();
    assert!(
        hits.is_empty(),
        "FsrsMetrics was retired with its CSS, locales and e2e tail \
         (uwuwu#2648); found leftover identifiers: {hits:?}"
    );
}
