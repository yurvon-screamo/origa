// Pure corpus-root resolution for `build.rs`, shared with the native pin
// in `tests/build_corpus_resolution.rs` (both include this file, so the
// tested code IS the build-script code). Mirrors `src/corpus.rs`
// `resolve_cdn_dir`: an empty value counts as unset at every level
// (ADR-024); with no home at all the relative `origa-cdn` keeps
// resolution total.

use std::ffi::OsStr;
use std::path::PathBuf;

fn resolve_corpus_dir(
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
