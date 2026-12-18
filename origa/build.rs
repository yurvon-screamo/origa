//! Build-time corpus probe.
//!
//! The local CDN corpus is machine state outside the repository
//! (`$ORIGA_CDN_DIR` or `~/origa-cdn` — the resolution contract lives in
//! `src/corpus.rs`, which is the single source of truth). On an unseeded
//! local machine corpus-dependent tests skip green — and libtest captures
//! the in-test skip markers, so a default `cargo test` run would look
//! silently green. In CI the same absence fails loudly. This probe surfaces
//! the local state where cargo can see it:
//! a `cargo:warning` printed on every build while the corpus is absent.
//! `manifest.json` is the sentinel every seeded corpus carries (the CDN
//! freshness manifest) — once the corpus appears, the rerun trigger
//! rebuilds this script and the warning stops.

// Pure resolver shared with `tests/build_corpus_resolution.rs` (uwuwu#2570
// review pin): the tested code is the build-script code. The included file
// carries its own `use` items.
include!("build_corpus.rs");

fn main() {
    let corpus_dir = resolve_corpus_dir(
        std::env::var_os("ORIGA_CDN_DIR").as_deref(),
        std::env::var_os("HOME").as_deref(),
        std::env::var_os("USERPROFILE").as_deref(),
    );

    println!("cargo:rerun-if-changed=build_corpus.rs");
    println!("cargo:rerun-if-env-changed=ORIGA_CDN_DIR");
    println!("cargo:rerun-if-env-changed=HOME");
    println!("cargo:rerun-if-env-changed=USERPROFILE");
    println!(
        "cargo:rerun-if-changed={}",
        corpus_dir.join("manifest.json").display()
    );

    // Sentinel per the module docs: manifest.json ships with every seeded
    // corpus. An existing-but-empty directory would otherwise be a silent
    // green (no warning, no markers) — exactly the state the probe exists
    // to surface.
    if !corpus_dir.join("manifest.json").exists() {
        println!(
            "cargo:warning=local corpus not seeded at {} (manifest.json missing) — \
             corpus-dependent tests will SKIP locally and FAIL in CI. \
             Seed it once (see AGENTS.md -> \"Local corpus\")",
            corpus_dir.display()
        );
    }
}
