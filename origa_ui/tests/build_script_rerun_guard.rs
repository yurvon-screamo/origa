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

#![cfg(not(target_arch = "wasm32"))] // std::fs does not exist on wasm32 (wasm-pack compiles this suite too)

use std::ffi::OsStr;
use std::path::PathBuf;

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
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("origa-cdn"));
    home.join("origa-cdn")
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

/// The corpus watches must match the actual contents of `cdn/well_known_set`:
/// corpus children present -> watches emitted (corpus updates invalidate the
/// cache); no children (empty or absent dir) -> no watches. A watch on a
/// missing path re-dirties the build script on every cargo run — the same
/// failure class as the font watch above. The exact per-child correspondence
/// is the generator's input contract (see the watch list in build.rs); this
/// pin only asserts the presence agreement, which covers both regressions:
/// an unconditional print (watch for an empty/absent dir) and a dropped
/// watch (children present but nothing invalidates the cache).
#[test]
fn well_known_watch_matches_corpus_state() {
    let content = script_output_content();
    let watch_count = content
        .lines()
        .map(str::trim)
        .filter_map(watch_path)
        // Component check, not a `cdn/well_known_set` substring: a custom
        // ORIGA_CDN_DIR (`/mnt/corpus`) does not contain that substring
        // (same class as the font watch heuristic above).
        .filter(|path| {
            path.components()
                .any(|c| c.as_os_str() == OsStr::new("well_known_set"))
        })
        .count();
    // Generated meta output lives inside the dir but is not a corpus child.
    let child_count = std::fs::read_dir(cdn_well_known_set_dir())
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy() != "well_known_sets_meta.json")
                .count()
        })
        .unwrap_or(0);
    if child_count > 0 {
        assert!(
            watch_count > 0,
            "cdn/well_known_set has {child_count} corpus children but the build script \
             output has no rerun-if-changed watch for them — corpus updates no longer \
             invalidate the origa_ui cache; see generate_well_known_meta in \
             origa_ui/build.rs",
        );
    } else {
        assert_eq!(
            watch_count, 0,
            "build script output emits {watch_count} watch(es) for an absent or empty \
             cdn/well_known_set — cargo re-dirties the build script on every invocation \
             and origa_ui recompiles on every build; the watch prints must stay behind \
             the existence checks (task 20261109234301-dd6s9tv)"
        );
    }
}

/// Env watches are the invalidation contract read by build.rs for every
/// `option_env!`/`env!` value it emits (ADR-024). Losing one silently bakes a
/// stale URL into the wasm bundle after an env change — the failure mode this
/// task originally investigated (turned out the directives were all in place;
/// this pins that they stay that way). `ORIGA_CDN_DIR` joined the list with
/// the font-source wiring (task 20261110041750-4bs23o3): losing its
/// directive silently bakes a stale font registry.
#[test]
fn env_watches_declared_for_read_env_vars() {
    let content = script_output_content();
    for var in [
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
