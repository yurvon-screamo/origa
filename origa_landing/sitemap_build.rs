//! The sitemap build step: render `public/sitemap.xml` from the
//! template, article URLs dated from their own frontmatter, the rest
//! from the release-date fallback chain. Article dates are collected
//! by sitemap_articles.

use crate::sitemap_articles::collect_article_lastmods;

/// Render `public/sitemap.xml` from `public/sitemap.xml.tmpl`.
///
/// Per-URL freshness contract (2026-08): **article URLs take their `<lastmod>`
/// from the article's own frontmatter**, so a re-deploy no longer stamps every
/// URL as "changed yesterday" — a uniform fresh lastmod teaches crawlers to
/// distrust the field entirely. Static pages and locale index pages keep the
/// release-date fallback chain below, because they have no per-page source of
/// truth available inside the Docker builder (the `.git` directory is too
/// large to copy into the image just for dates).
///
/// Fallback precedence for non-article URLs: `ORIGA_BUILD_DATE` (set by CI,
/// e.g. `docker.yml`) → last commit date of the template (`git log`) →
/// `1970-01-01` sentinel with a warning. The sentinel keeps local builds green
/// in environments without git history; CI always supplies `ORIGA_BUILD_DATE`.
pub(crate) fn generate_sitemap(manifest_dir: &str) {
    println!("cargo:rerun-if-changed=public/sitemap.xml.tmpl");
    println!("cargo:rerun-if-env-changed=ORIGA_BUILD_DATE");
    println!("cargo:rerun-if-changed=content");

    let base = std::path::Path::new(manifest_dir);
    let tmpl_path = base.join("public/sitemap.xml.tmpl");
    let out_path = base.join("public/sitemap.xml");

    let tmpl = match std::fs::read_to_string(&tmpl_path) {
        Ok(s) => s,
        Err(e) => panic!("failed to read {}: {e}", tmpl_path.display()),
    };

    let default_lastmod = std::env::var("ORIGA_BUILD_DATE")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| git_lastmod(manifest_dir))
        .unwrap_or_else(|| {
            println!(
                "cargo:warning=sitemap lastmod: no ORIGA_BUILD_DATE and no git, using 1970-01-01"
            );
            "1970-01-01".to_string()
        });

    let article_dates = collect_article_lastmods(manifest_dir);
    let rendered = tmpl.replace("{{LASTMOD}}", "{{LASTMOD_PENDING}}");
    let final_xml = apply_per_url_lastmod(&rendered, &default_lastmod, &article_dates);

    std::fs::write(&out_path, final_xml)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", out_path.display()));
}

/// Replace each pending `<lastmod>{{LASTMOD_PENDING}}</lastmod>` that follows a
/// `<loc>` with the date mapped from that URL. URLs absent from the article
/// map keep `default_date`. Panics on structural template damage (unclosed
/// `<loc>`/`<lastmod>`) — a broken sitemap must fail the build loudly.
fn apply_per_url_lastmod(
    rendered: &str,
    default_date: &str,
    article_dates: &std::collections::HashMap<String, String>,
) -> String {
    const LOC_OPEN: &str = "<loc>";
    const LOC_CLOSE: &str = "</loc>";
    const LM_OPEN: &str = "<lastmod>";
    const LM_CLOSE: &str = "</lastmod>";
    const PENDING: &str = "<lastmod>{{LASTMOD_PENDING}}</lastmod>";

    let mut out = String::with_capacity(rendered.len());
    let mut rest = rendered;
    while let Some(loc_idx) = rest.find(LOC_OPEN) {
        let after_loc = &rest[loc_idx + LOC_OPEN.len()..];
        let url_end = after_loc
            .find(LOC_CLOSE)
            .unwrap_or_else(|| panic!("sitemap template: unclosed <loc> near {after_loc}"));
        let url = &after_loc[..url_end];

        let tail = &after_loc[url_end + LOC_CLOSE.len()..];
        let lm_idx = tail
            .find(PENDING)
            .unwrap_or_else(|| panic!("sitemap template: <loc> without pending <lastmod>: {url}"));

        out.push_str(&rest[..loc_idx + LOC_OPEN.len()]);
        out.push_str(url);
        out.push_str(LOC_CLOSE);
        out.push_str(&tail[..lm_idx]);

        // The template URLs carry the canonical origin (origa.jp since
        // origa#3235); cut the path from the URL itself so a build env
        // pointing at another origin cannot silently flatten every lastmod
        // to the default date.
        let path = match url.split_once("://") {
            Some((_, rest)) => match rest.find('/') {
                Some(idx) => &rest[idx..],
                None => "/",
            },
            None => url,
        };
        let date = article_dates.get(path).map_or(default_date, |d| d);
        out.push_str(LM_OPEN);
        out.push_str(date);
        out.push_str(LM_CLOSE);

        rest = &tail[lm_idx + PENDING.len()..];
    }
    out.push_str(rest);
    out
}

/// Best-effort last-modified date of the sitemap template, as an ISO-8601
/// `YYYY-MM-DD` string. Returns `None` when git is unavailable (no `.git`,
/// git not on PATH) so the caller can fall back to the sentinel.
///
/// `--follow` spans the `sitemap.xml -> sitemap.xml.tmpl` rename so a fresh
/// checkout still resolves a date from the template's pre-rename history.
fn git_lastmod(manifest_dir: &str) -> Option<String> {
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
