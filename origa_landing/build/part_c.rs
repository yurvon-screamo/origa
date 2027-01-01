//! Part of `build.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Best-effort last-modified date of the sitemap template, as an ISO-8601
/// `YYYY-MM-DD` string. Returns `None` when git is unavailable (no `.git`,
/// git not on PATH) so the caller can fall back to the sentinel.
///
/// `--follow` spans the `sitemap.xml -> sitemap.xml.tmpl` rename so a fresh
/// checkout still resolves a date from the template's pre-rename history.
pub(crate) fn git_lastmod(manifest_dir: &str) -> Option<String> {
    let output = std::process::Command::new("git")
        .args([
            "log",
            "-1",
            "--format=%cd",
            "--date=short",
            "--follow",
            "--",
            "public/sitemap.xml.tmpl",
        ])
        .current_dir(manifest_dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let date = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if date.is_empty() { None } else { Some(date) }
}
