//! Drift guard for the font staging hook in `origa_ui/Trunk.toml`.
//!
//! Fonts reach `dist/public/fonts` through the trunk `pre_build` hook
//! (`cargo run -p origa-stage-fonts`). Deleting the `[[hooks]]` block
//! compiles silently and ships a dist with an empty fonts directory —
//! the first plain `trunk build --release` in a clean tree loses all
//! brand typography (the defect fixed by origa#3221). No other local
//! gate reads `Trunk.toml`, so this pin exists (uwuwu#3233). The CI
//! post-build count check lives in `ci.yml` after each WASM build.

#![allow(clippy::unwrap_used, clippy::expect_used)]

const TRUNK_TOML: &str = include_str!("../Trunk.toml");

#[test]
fn trunk_toml_stages_fonts_before_build() {
    let hooks = TRUNK_TOML
        .split("[[hooks]]")
        .nth(1)
        .expect("Trunk.toml must contain a [[hooks]] block staging the fonts");
    assert!(
        hooks.contains("stage = \"pre_build\""),
        "font staging hook must run at pre_build stage"
    );
    assert!(
        hooks.contains("command = \"cargo\""),
        "font staging hook must run cargo"
    );
    assert!(
        hooks.contains("origa-stage-fonts"),
        "font staging hook must run the origa-stage-fonts crate"
    );
}
