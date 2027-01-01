//! Part of `build.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Shell out to `npx tailwindcss` (via `cmd /C` on Windows). A non-zero exit
/// is a genuine build error — this branch only runs when Tailwind IS
/// installed — so it fails loudly. A missing `npx` binary (production Docker
/// image has no node) keeps the build going: the committed stylesheet is the
/// contract there, and the caller's post-check enforces its presence.
pub(crate) fn run_tailwind(input: &std::path::Path, output: &std::path::Path, manifest_dir: &str) {
    let result = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args([
                "/C",
                "npx",
                "tailwindcss",
                "--input",
                input.to_str().unwrap(),
                "--output",
                output.to_str().unwrap(),
                "--minify",
            ])
            .current_dir(manifest_dir)
            .status()
    } else {
        std::process::Command::new("npx")
            .args([
                "tailwindcss",
                "--input",
                input.to_str().unwrap(),
                "--output",
                output.to_str().unwrap(),
                "--minify",
            ])
            .current_dir(manifest_dir)
            .status()
    };

    match result {
        Ok(s) if s.success() => {},
        Ok(s) => panic!(
            "CSS build failed: npx tailwindcss exited with {s}. \
             Tailwind is installed in origa_landing/node_modules, so reproduce with \
             `npm run build:css` there and check tailwind.config.js and style/*.css."
        ),
        Err(e) => {
            println!("cargo:warning=npx not available, skipping CSS rebuild: {e}");
        },
    }
}
/// Read the `lastmod:` value from a markdown file's frontmatter block. Manual
/// line scan instead of a YAML crate: one fixed field, zero dependencies.
pub(crate) fn frontmatter_lastmod(path: &std::path::Path) -> Option<String> {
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
