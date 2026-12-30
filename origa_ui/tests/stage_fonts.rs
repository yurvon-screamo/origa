//! Tests for the shared font staging module (`origa_ui/stage_fonts.rs`).
//!
//! The module is the single copy routine behind both staging sites: the
//! `origa-stage-fonts` binary that trunk runs through its `pre_build` hook
//! (before trunk copies `public/` into the dist) and `build.rs`, which keeps
//! `public/fonts` in sync on incremental cargo rebuilds.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "../stage_fonts.rs"]
mod stage_fonts;

use std::fs;
use std::path::Path;
use std::time::SystemTime;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "origa-stage-fonts-{name}-{}-{:?}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("source/fonts")).expect("temp source dir");
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent dir");
    }
    fs::write(path, bytes).expect("write file");
}

fn names(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

#[test]
fn copies_woff2_and_ignores_other_extensions() {
    let root = temp_dir("copy");
    let src = root.join("source/fonts");
    let dest = root.join("dest/fonts");
    write(&src.join("a.woff2"), b"aaa");
    write(&src.join("b.WOFF2"), b"upper");
    write(&src.join("notes.txt"), b"not a font");
    write(&src.join("c.ttf"), b"ttf");

    let staged = stage_fonts::stage_fonts(&src, &dest).expect("staging succeeds");

    assert_eq!(staged, 1);
    assert_eq!(names(&dest), ["a.woff2"]);
    assert_eq!(fs::read(dest.join("a.woff2")).unwrap(), b"aaa");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn does_not_rewrite_identical_bytes_and_rewrites_changed_ones() {
    let root = temp_dir("rewrite");
    let src = root.join("source/fonts");
    let dest = root.join("dest/fonts");
    write(&src.join("a.woff2"), b"same");
    write(&src.join("b.woff2"), b"old");
    stage_fonts::stage_fonts(&src, &dest).unwrap();
    let before = fs::metadata(dest.join("a.woff2"))
        .unwrap()
        .modified()
        .unwrap();

    // Change one source file, keep the other identical.
    write(&src.join("b.woff2"), b"new");
    std::thread::sleep(std::time::Duration::from_millis(20));
    let staged = stage_fonts::stage_fonts(&src, &dest).unwrap();

    assert_eq!(staged, 2);
    let after = fs::metadata(dest.join("a.woff2"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        before, after,
        "an identical file must not be rewritten (mtime would invalidate rebuilds)"
    );
    assert_eq!(fs::read(dest.join("b.woff2")).unwrap(), b"new");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn removes_stale_woff2_missing_from_the_source() {
    let root = temp_dir("prune");
    let src = root.join("source/fonts");
    let dest = root.join("dest/fonts");
    write(&src.join("kept.woff2"), b"kept");
    write(&dest.join("kept.woff2"), b"kept");
    write(&dest.join("removed.woff2"), b"stale");
    write(&dest.join("manual.txt"), b"untouched");

    let staged = stage_fonts::stage_fonts(&src, &dest).unwrap();

    assert_eq!(staged, 1);
    assert_eq!(names(&dest), ["kept.woff2", "manual.txt"]);
    fs::remove_dir_all(&root).ok();
}

#[test]
fn missing_source_dir_is_a_no_op() {
    let root = temp_dir("missing");
    let dest = root.join("dest/fonts");
    // The helper creates `source/fonts`; a machine without the corpus has none.
    fs::remove_dir_all(root.join("source")).unwrap();

    let staged = stage_fonts::stage_fonts(&root.join("source/fonts"), &dest).unwrap();

    assert_eq!(staged, 0);
    assert!(!dest.exists(), "no destination is created without a source");
    fs::remove_dir_all(&root).ok();
}

#[test]
fn read_error_is_reported_not_panicked() {
    let root = temp_dir("error");
    let src = root.join("source/fonts");
    let dest = root.join("dest/fonts");
    // A directory with a `.woff2` name cannot be read as a file.
    fs::create_dir_all(src.join("dir.woff2")).unwrap();

    let result = stage_fonts::stage_fonts(&src, &dest);

    let message = result.expect_err("an unreadable source must be an error");
    assert!(
        message.contains("dir.woff2"),
        "message names the file: {message}"
    );
    fs::remove_dir_all(&root).ok();
}
