//! E2E guard: the deploy-window pin gate must stay WIRED into the corpus
//! binaries' loaders (see `common/grammar_corpus.rs`).
//!
//! The unit tests inside `common/grammar_corpus.rs` cover the gate logic
//! itself, but nothing there proves the gate is still called by the three
//! corpus binaries: delete the `corpus_pin_drifted` call from
//! `ensure_corpus_loaded` / `ensure_grammar_loaded` /
//! `merge_twins_match_the_shipped_v3_corpus` and the unit tests stay
//! green while the red-on-foreign-diff deploy-window class returns. These
//! tests spawn each compiled corpus binary with `ORIGA_CDN_DIR` — the
//! override the gate's `cdn_dir()` resolves first — pointing at a drifted
//! corpus, and assert the binary stays green AND
//! its shipped-corpus tests skipped via the `[skip] … corpus drift`
//! marker (visible because the harness runs with `--nocapture`).
//!
//! A missing corpus binary or a stale one is a loud failure, not a skip:
//! a guard that goes green without checking is the defect this suite
//! closes. Freshness is judged from the binary's cargo depfile — the
//! inputs of the test target (the test file, `#[path]` modules and
//! `include_str!` files). Library sources under `origa/src/**` are NOT
//! listed there, so after editing them a full `cargo test -p origa` rebuilds
//! and validates the corpus binaries. Changing features, RUSTFLAGS or profile
//! settings is a different configuration: cargo may keep a fresher binary
//! built with the old settings, and a full run alone does not relink it —
//! rebuild with a clean target dir for an authoritative check.
//!
//! Run: `cargo test -p origa --test grammar_pin_gate_e2e`.

use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use rstest::rstest;

#[path = "common/pin_gate_artifacts.rs"]
mod artifacts;

use artifacts::{CorpusBinary, StaleInput, find_corpus_binary, stale_inputs, workspace_root};

fn format_time(time: SystemTime) -> String {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(elapsed) => format!(
            "{}s {:03}ms since epoch",
            elapsed.as_secs(),
            elapsed.subsec_millis()
        ),
        Err(error) => format!("{}s before epoch", error.duration().as_secs()),
    }
}

fn format_stale(inputs: &[StaleInput]) -> String {
    inputs
        .iter()
        .map(|input| match input.modified {
            Some(time) => format!("{} ({})", input.path.display(), format_time(time)),
            None => format!("{} (missing)", input.path.display()),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn assert_fresh(binary_name: &str, binary: &CorpusBinary) {
    let stale = stale_inputs(binary, &workspace_root());
    assert!(
        stale.is_empty(),
        "{binary_name} binary {} ({}) predates its inputs; stale inputs: {}; \
         run a full `cargo test -p origa` to rebuild the corpus suites. \
         Inputs are the test target's depfile entries: edits under origa/src/** are \
         not detected here — a full run is authoritative for source edits. After \
         changing features, RUSTFLAGS or profile settings, rebuild with a clean \
         target dir: a full run alone does not relink a binary of the previous \
         configuration",
        binary.path.display(),
        format_time(binary.modified),
        format_stale(&stale)
    );
}

/// Sandbox with a drifted corpus: `<sandbox>/grammar/grammar_v3.json`
/// exists but is not the pinned version (deploy window open). Returns the
/// sandbox corpus dir — exactly the value the gate's `cdn_dir()` reads
/// from the runtime `ORIGA_CDN_DIR` override.
fn sandbox_with_drifted_corpus() -> PathBuf {
    let sandbox = std::env::temp_dir().join(format!(
        "origa-pin-gate-e2e-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("clock is after epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(sandbox.join("grammar")).expect("sandbox must be creatable");
    std::fs::write(
        sandbox.join("grammar/grammar_v3.json"),
        "drifted probe corpus — deliberately not the pinned version",
    )
    .expect("drifted corpus must be writable");
    sandbox
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn drifted_corpus_skips_with_the_marker_and_stays_green(#[case] binary_name: &str) {
    let binary = find_corpus_binary(binary_name);
    assert_fresh(binary_name, &binary);

    let sandbox_cdn = sandbox_with_drifted_corpus();
    let output = Command::new(&binary.path)
        .arg("--nocapture")
        .env("ORIGA_CDN_DIR", &sandbox_cdn)
        .output()
        .expect("corpus binary must spawn");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let _ = std::fs::remove_dir_all(&sandbox_cdn);

    assert!(
        output.status.success(),
        "{binary_name} must stay green while the deploy window is open \
         (exit {:?}); a non-zero exit under a drifted corpus also means the \
         pin gate may no longer be wired into its loader (the binary parsed \
         the drift instead of skipping); stderr:\n{stderr}",
        output.status.code()
    );
    assert!(
        stdout.contains("test result: ok"),
        "{binary_name} did not report a green test summary; stdout:\n{stdout}"
    );
    assert!(
        stderr.contains(&format!("[skip] {binary_name}: corpus drift")),
        "{binary_name} executed shipped-corpus tests against a drifted corpus without \
         printing the [skip] corpus drift marker — the pin gate is no longer wired into \
         its loader (red-on-foreign-diff class); stderr:\n{stderr}"
    );
}
