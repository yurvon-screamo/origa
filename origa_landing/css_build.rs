//! The CSS build step: freshness check over the style sources, the
//! Tailwind rebuild when installed (committed stylesheet otherwise),
//! and the FNV-1a cache tag over the built stylesheet.

use crate::css_rebuild;

// FNV-1a cache tag over the BUILT stylesheet, exported as
// `LANDING_CSS_VERSION`. app.rs appends it to the stylesheet URL
// (`?v=<tag>`): the CSS route is served `max-age=31536000, immutable`, so a
// content-derived tag is the only safe cache-busting contract — a manual
// stamp inevitably goes stale and returning visitors keep old CSS.
pub(crate) fn emit_css_cache_tag(manifest_dir: &str) {
    println!("cargo:rerun-if-changed=style/landing.processed.css");
    let path = std::path::Path::new(manifest_dir).join("style/landing.processed.css");
    let bytes = std::fs::read(&path).unwrap_or_default();
    let mut hash: u32 = 0x811c_9dc5;
    for byte in &bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    println!("cargo:rustc-env=LANDING_CSS_VERSION={hash:08x}");
}

pub(crate) fn build_css() {
    println!("cargo:rerun-if-changed=style/landing.css");
    println!("cargo:rerun-if-changed=style/input.css");
    println!("cargo:rerun-if-changed=tailwind.config.js");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let base = std::path::Path::new(&manifest_dir);
    let input = base.join("style/landing.css");
    let input_extra = base.join("style/input.css");
    let output = base.join("style/landing.processed.css");

    let output_mtime = output.metadata().ok().and_then(|m| m.modified().ok());

    let skip = output.exists()
        && output_mtime.is_some_and(|out_time| {
            let main_fresh = input
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .is_some_and(|t| out_time >= t);

            let extra_fresh = input_extra
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .is_some_and(|t| out_time >= t);

            main_fresh && extra_fresh
        });

    if skip {
        return;
    }

    // Issue #832: a fresh clone has no node_modules, and the production
    // Docker image has no node at all — both must keep building with the
    // committed stylesheet instead of panicking on a dead `npx` call.
    let tailwind_installed = base.join("node_modules/tailwindcss/package.json").exists();
    match css_rebuild::css_rebuild_action(tailwind_installed, output.exists()) {
        css_rebuild::CssAction::Rebuild => run_tailwind(&input, &output, &manifest_dir),
        css_rebuild::CssAction::UseExisting => {
            println!(
                "cargo:warning=Tailwind CSS not installed (no origa_landing/node_modules): \
                 keeping {}; it may be stale. \
                 Run `npm ci` (or `bun install`) in origa_landing/ to rebuild CSS.",
                output.display()
            );
        },
        // No warning here: the post-check below fails the build with the
        // full explanation and install instructions.
        css_rebuild::CssAction::Fail => {},
    }

    // Every non-skip path must leave a stylesheet on disk. Without it the
    // binary serves 404 on `/landing.processed.css` (server.rs ServeFile)
    // with an empty LANDING_CSS_VERSION cache tag — a silently broken site.
    if !output.exists() {
        panic!(
            "{} is missing and the Tailwind CSS rebuild is unavailable. \
             Run `npm ci` (or `bun install`) in origa_landing/, then rebuild.",
            output.display()
        );
    }
}

/// Shell out to `npx tailwindcss` (via `cmd /C` on Windows). A non-zero exit
/// is a genuine build error — this branch only runs when Tailwind IS
/// installed — so it fails loudly. A missing `npx` binary (production Docker
/// image has no node) keeps the build going: the committed stylesheet is the
/// contract there, and the caller's post-check enforces its presence.
fn run_tailwind(input: &std::path::Path, output: &std::path::Path, manifest_dir: &str) {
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
