//! Article dates for the sitemap: map every article's sitemap URL path
//! to its frontmatter `lastmod` date. Files without a parsable
//! `lastmod:` are silently skipped — they fall back to the default date
//! rather than failing the build over a content nit.

use std::collections::HashMap;

/// Map every article's sitemap URL path to its frontmatter `lastmod` date.
///
/// Scans `content/blog/<locale>/<slug>.md` and `content/docs/<locale>/<slug>.md`
/// (plus each docs `index.md`) for a `lastmod:` line inside the YAML header.
pub(crate) fn collect_article_lastmods(
    manifest_dir: &str,
) -> std::collections::HashMap<String, String> {
    let mut map = HashMap::new();
    let base = std::path::Path::new(manifest_dir).join("content");
    let locale_prefixes: &[(&str, &str)] = &[
        ("en", ""),
        ("ru", "/ru"),
        ("ko", "/ko"),
        ("vi", "/vi"),
        ("ja", "/ja"),
    ];
    for dir in ["blog", "docs"] {
        for (code, prefix) in locale_prefixes {
            scan_article_dir(&mut map, &base, dir, code, prefix);
        }
    }
    map
}

/// Scan one `content/<section>/<locale>/` directory into the date map.
fn scan_article_dir(
    map: &mut HashMap<String, String>,
    base: &std::path::Path,
    dir: &str,
    code: &str,
    prefix: &str,
) {
    let dir_path = base.join(dir).join(code);
    let entries = match std::fs::read_dir(&dir_path) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let stem = match path.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => continue,
        };
        let Some(date) = frontmatter_lastmod(&path) else {
            continue;
        };
        let slug_path = if stem == "index" && dir == "docs" {
            format!("{prefix}/{dir}")
        } else {
            format!("{prefix}/{dir}/{stem}")
        };
        map.insert(slug_path, date);
    }
}

/// Read the `lastmod:` value from a markdown file's frontmatter block. Manual
/// line scan instead of a YAML crate: one fixed field, zero dependencies.
fn frontmatter_lastmod(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut closed = false;
    for line in text.lines() {
        let trimmed = line.trim_end();
        if trimmed == "---" {
            if closed {
                return None;
            }
            closed = true;
            continue;
        }
        if !closed {
            continue;
        }
        if trimmed == "---" {
            return None;
        }
        if let Some(value) = trimmed.strip_prefix("lastmod:") {
            let date = value.trim().trim_matches('"');
            if date.len() == 10 && date.as_bytes()[4] == b'-' {
                return Some(date.to_string());
            }
            return None;
        }
    }
    None
}
