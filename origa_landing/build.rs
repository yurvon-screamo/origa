// Build-time code: it panics with a message instead of returning `Result` (the
// contract of `build.rs`); none of it ships in the binary.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "build_config.rs"]
mod build_config;
#[path = "css_build.rs"]
mod css_build;
#[path = "css_rebuild.rs"]
mod css_rebuild;
#[path = "sitemap_articles.rs"]
mod sitemap_articles;
#[path = "sitemap_build.rs"]
mod sitemap_build;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let landing_base_url = build_config::resolve_env(
        std::env::var("ORIGA_LANDING_BASE_URL").ok().as_deref(),
        build_config::DEFAULT_LANDING,
    );
    println!("cargo:rustc-env=ORIGA_LANDING_BASE_URL={landing_base_url}");
    println!("cargo:rerun-if-env-changed=ORIGA_LANDING_BASE_URL");
    println!("cargo:rerun-if-changed=build_config.rs");
    println!("cargo:rerun-if-changed=css_rebuild.rs");
    println!("cargo:rerun-if-changed=css_build.rs");
    println!("cargo:rerun-if-changed=sitemap_build.rs");
    println!("cargo:rerun-if-changed=sitemap_articles.rs");

    let app_base_url = std::env::var("ORIGA_APP_BASE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| panic!("ORIGA_APP_BASE_URL env var must be set"));
    println!("cargo:rustc-env=ORIGA_APP_BASE_URL={app_base_url}");
    println!("cargo:rerun-if-env-changed=ORIGA_APP_BASE_URL");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");

    css_build::build_css();
    css_build::emit_css_cache_tag(&manifest_dir);
    sitemap_build::generate_sitemap(&manifest_dir);
}
