// Build-time code: it panics with a message instead of returning `Result` (the
// contract of `build.rs`); none of it ships in the binary.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports)]
#[path = "build/part_b.rs"]
mod part_b;

#[allow(unused_imports, wildcard_imports)]
use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
#[path = "build/part_c.rs"]
mod part_c;

#[allow(unused_imports)]
#[path = "build/part_a.rs"]
mod part_a;
#[path = "build_config.rs"]
mod build_config;
#[path = "css_rebuild.rs"]
mod css_rebuild;


// FNV-1a cache tag over the BUILT stylesheet, exported as
// `LANDING_CSS_VERSION`. app.rs appends it to the stylesheet URL
// (`?v=<tag>`): the CSS route is served `max-age=31536000, immutable`, so a
// content-derived tag is the only safe cache-busting contract — a manual
// stamp inevitably goes stale and returning visitors keep old CSS.
fn emit_css_cache_tag(manifest_dir: &str) {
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

pub(crate) fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let landing_base_url = build_config::resolve_env(
        std::env::var("ORIGA_LANDING_BASE_URL").ok().as_deref(),
        build_config::DEFAULT_LANDING,
    );
    println!("cargo:rustc-env=ORIGA_LANDING_BASE_URL={landing_base_url}");
    println!("cargo:rerun-if-env-changed=ORIGA_LANDING_BASE_URL");
    println!("cargo:rerun-if-changed=build_config.rs");
    println!("cargo:rerun-if-changed=css_rebuild.rs");

    let app_base_url = std::env::var("ORIGA_APP_BASE_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| panic!("ORIGA_APP_BASE_URL env var must be set"));
    println!("cargo:rustc-env=ORIGA_APP_BASE_URL={app_base_url}");
    println!("cargo:rerun-if-env-changed=ORIGA_APP_BASE_URL");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");

    build_css();
    emit_css_cache_tag(&manifest_dir);
    generate_sitemap(&manifest_dir);
}
