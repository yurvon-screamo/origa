//! Stage the bundled fonts before trunk starts its build stages.
//!
//! trunk copies `public/` into the dist before cargo runs `origa_ui`'s
//! `build.rs`, so a first build in a clean tree shipped a dist without
//! `public/fonts` (uwuwu#3221). `Trunk.toml` runs this binary through
//! the `[[hooks]] stage = "pre_build"` hook, so the mirror is on disk before that copy.
//!
//! Exit code 0 also when the corpus has no `fonts/` directory: the build must
//! stay green on a machine without the corpus; `end2end/shots` preflight
//! names the missing fonts.

// Developer tool, not shipped code: it panics with a message instead of
// returning `Result`; the production rule against `unwrap`/`expect` does not apply.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "../../corpus_dir.rs"]
mod corpus_dir;
#[path = "../../stage_fonts.rs"]
mod stage_fonts;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let corpus_dir = corpus_dir::resolve_corpus_dir(
        env::var_os("ORIGA_CDN_DIR").as_deref(),
        env::var_os("HOME").as_deref(),
        env::var_os("USERPROFILE").as_deref(),
    );
    let src_dir = corpus_dir.join("fonts");
    // Compile-time manifest dir of this crate (`origa_ui/stage_fonts/`);
    // the mirror lives in the sibling `origa_ui/public/fonts`.
    let dest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate has a parent directory")
        .join("public")
        .join("fonts");

    match stage_fonts::stage_fonts(&src_dir, &dest_dir) {
        Ok(count) => {
            eprintln!(
                "origa-stage-fonts: staged {count} bundled font(s) into public/fonts/ from {}",
                src_dir.display()
            );
            ExitCode::SUCCESS
        },
        Err(message) => fail(&message),
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("origa-stage-fonts: {message}");
    ExitCode::FAILURE
}
