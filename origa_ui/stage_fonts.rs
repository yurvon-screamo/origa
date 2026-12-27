//! Copy the canonical `cdn/fonts/*.woff2` into `origa_ui/public/fonts/`.
//!
//! Shared by two staging sites through `#[path]`:
//!
//! - the `origa-stage-fonts` binary (`origa_ui/stage_fonts/`), which trunk
//!   runs through the `[[hooks]] stage = "pre_build"` hook in `Trunk.toml`: trunk copies
//!   `public/` into the dist before cargo starts `build.rs`, so the fonts have
//!   to be on disk before any trunk stage;
//! - `origa_ui/build.rs`, which keeps the mirror in sync on incremental cargo
//!   rebuilds inside one `trunk serve` session.
//!
//! trunk does not accept assets outside the `index.html` directory
//! (trunk-rs/trunk#1045), so the canonical files are staged inside `public/`
//! first and served at `/fonts/` on the local origin. `public/fonts/` is
//! gitignored: `cdn/fonts/` remains the single source of truth.
//!
//! Idempotent: a target file is rewritten only when its bytes differ from the
//! source, so no-op copies do not invalidate incremental rebuilds.

use std::fs;
use std::path::Path;

/// Mirror `src_dir/*.woff2` into `dest_dir`.
///
/// Returns the number of source fonts present after the call. A missing
/// `src_dir` is a no-op that returns `Ok(0)` and creates nothing: a fresh
/// checkout without CDN assets must still build (`font_face` degrades to an
/// empty registry and system fallback fonts). Any other I/O failure is an
/// `Err` carrying the path.
pub fn stage_fonts(src_dir: &Path, dest_dir: &Path) -> Result<usize, String> {
    if !src_dir.is_dir() {
        return Ok(0);
    }

    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to create {}: {e}", dest_dir.display()))?;

    let mut staged: Vec<String> = Vec::new();
    for entry in fs::read_dir(src_dir)
        .map_err(|e| format!("Failed to read {}: {e}", src_dir.display()))?
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("woff2") {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let dest = dest_dir.join(filename);
        copy_if_changed(&path, &dest)?;
        staged.push(filename.to_owned());
    }

    prune_stale(dest_dir, &staged)?;
    Ok(staged.len())
}

/// Copy `src` to `dest` unless `dest` already holds the same bytes.
fn copy_if_changed(src: &Path, dest: &Path) -> Result<(), String> {
    let src_bytes =
        fs::read(src).map_err(|e| format!("Failed to read source font {}: {e}", src.display()))?;
    let copy_needed = match fs::read(dest) {
        Ok(dest_bytes) => src_bytes != dest_bytes,
        Err(_) => true,
    };
    if copy_needed {
        fs::copy(src, dest).map_err(|e| format!("Failed to stage font {}: {e}", src.display()))?;
    }
    Ok(())
}

/// Remove `*.woff2` files from `dest_dir` that are no longer in `staged`, so
/// the mirror never ships a removed subset. Other files are left alone.
fn prune_stale(dest_dir: &Path, staged: &[String]) -> Result<(), String> {
    for entry in fs::read_dir(dest_dir)
        .map_err(|e| format!("Failed to read {}: {e}", dest_dir.display()))?
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("woff2") {
            continue;
        }
        let still_canonical = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| staged.iter().any(|s| s == name));
        if !still_canonical {
            // Best-effort, as in the original `build.rs` body: a stale file
            // locked by another process (Windows) must not fail the build.
            let _ = fs::remove_file(&path);
        }
    }
    Ok(())
}
