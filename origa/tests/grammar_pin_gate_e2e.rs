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
//! corpus (or none at all), and check BOTH modes: without `CI` the binary
//! stays green with its shipped-corpus tests skipped via the `[skip] …`
//! marker (the legal local deploy window / unseeded machine), with `CI` it
//! fails loudly instead — a green CI job must mean the corpus invariant was
//! checked. The other five corpus consumers (radicals, translation,
//! dictionary, tokenizer, well-known sets) get the same two-mode absence
//! proof here — the corpus-less CI step only covers the lib suite. The
//! three `utils` consumers (`word_identity_table_contract`,
//! `grammar_precompute_readings`, `precompute_skip`) stay outside this guard
//! by construction: it runs in profiles that build only `origa` (the
//! `cargo llvm-cov -p origa` coverage job does not build utils binaries), and
//! the precompute suites additionally resolve a second corpus root
//! (`<workspace>/cdn`) that is seeded in CI, so a sandbox override cannot
//! force their absence branch. Their gate wiring is exercised by their own
//! suites, not here; covering them would require extending the coverage job
//! as well as the lookup. Their drift pins are different files, so the
//! grammar-drift and EISDIR cases stay scoped to the three grammar binaries.
//! Every harness runs with `--nocapture` so markers are visible.
//!
//! A missing corpus binary or a stale one is a loud failure, not a skip:
//! a guard that goes green without checking is the defect this suite
//! closes. Freshness is judged from the whole compiled artifact chain:
//! the test target's depfile (the test file, `#[path]` modules and
//! `include_str!` files) plus the freshest `liboriga` depfile, whose inputs
//! are the library sources under `origa/src/**`. A binary built before an
//! edit to either input is red, including an edit to the gate wiring itself.
//! Changing features, RUSTFLAGS or profile settings is a different
//! configuration: cargo may keep a fresher binary built with the old
//! settings, and a full run alone does not relink it — rebuild with a clean
//! target dir for an authoritative check.
//!
//! Run: `cargo test --workspace --exclude origa_landing` (the corpus
//! binaries must exist), or `cargo test -p origa --test grammar_pin_gate_e2e`
//! in a profile that already has them.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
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
        "{binary_name} binary {} ({}) predates its artifact inputs; stale inputs: {}; \
         run a full `cargo test --workspace --exclude origa_landing` to rebuild the \
         corpus suites. Inputs come from the test target's depfile and the linked \
         `liboriga` depfile, so edits under origa/src/** are covered. After changing \
         features, RUSTFLAGS or profile settings, rebuild with a clean target dir: \
         a full run alone does not relink a binary of the previous configuration",
        binary.path.display(),
        format_time(binary.modified),
        format_stale(&stale)
    );
}

/// Unique sandbox corpus dir — exactly the value the gate's `cdn_dir()`
/// reads from the runtime `ORIGA_CDN_DIR` override.
fn sandbox_dir(kind: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "origa-pin-gate-e2e-{kind}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("clock is after epoch")
            .as_nanos()
    ))
}

/// Sandbox with a drifted corpus: the file exists but is not the pinned
/// version (deploy window open).
fn sandbox_with_drifted_corpus() -> PathBuf {
    let sandbox = sandbox_dir("drifted");
    std::fs::create_dir_all(sandbox.join("grammar")).expect("sandbox must be creatable");
    std::fs::write(
        sandbox.join("grammar/grammar_v3.json"),
        "drifted probe corpus — deliberately not the pinned version",
    )
    .expect("drifted corpus must be writable");
    sandbox
}

/// Sandbox without any corpus — the unseeded-machine branch.
fn sandbox_without_corpus() -> PathBuf {
    let sandbox = sandbox_dir("absent");
    std::fs::create_dir_all(&sandbox).expect("sandbox must be creatable");
    sandbox
}

/// Sandbox where a directory occupies the grammar file path (EISDIR) —
/// present-but-broken must panic in both modes.
fn sandbox_with_eisdir_corpus() -> PathBuf {
    let sandbox = sandbox_dir("eisdir");
    std::fs::create_dir_all(sandbox.join("grammar/grammar_v3.json"))
        .expect("sandbox EISDIR probe must be creatable");
    sandbox
}

fn run_with_sandbox(
    binary_name: &str,
    sandbox_cdn: PathBuf,
    ci: bool,
) -> (String, String, std::process::ExitStatus) {
    let binary = find_corpus_binary(binary_name);
    assert_fresh(binary_name, &binary);

    let mut command = Command::new(&binary.path);
    command
        .arg("--nocapture")
        .env("ORIGA_CDN_DIR", &sandbox_cdn);
    if ci {
        command.env("CI", "true");
    } else {
        command.env_remove("CI");
    }
    let output = command.output().expect("corpus binary must spawn");

    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let _ = std::fs::remove_dir_all(&sandbox_cdn);

    (stdout, stderr, output.status)
}

fn run_with_drifted_corpus(
    binary_name: &str,
    ci: bool,
) -> (String, String, std::process::ExitStatus) {
    run_with_sandbox(binary_name, sandbox_with_drifted_corpus(), ci)
}

fn run_without_corpus(binary_name: &str, ci: bool) -> (String, String, std::process::ExitStatus) {
    run_with_sandbox(binary_name, sandbox_without_corpus(), ci)
}

fn run_with_eisdir_corpus(
    binary_name: &str,
    ci: bool,
) -> (String, String, std::process::ExitStatus) {
    run_with_sandbox(binary_name, sandbox_with_eisdir_corpus(), ci)
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn drifted_corpus_skips_with_the_marker_and_stays_green_locally(#[case] binary_name: &str) {
    let (stdout, stderr, status) = run_with_drifted_corpus(binary_name, false);

    assert!(
        status.success(),
        "{binary_name} must stay green while the deploy window is open \
         (exit {:?}); a non-zero exit under a drifted corpus also means the \
         pin gate may no longer be wired into its loader (the binary parsed \
         the drift instead of skipping); stderr:\n{stderr}",
        status.code()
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

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn drifted_corpus_fails_loud_in_ci(#[case] binary_name: &str) {
    let (stdout, stderr, status) = run_with_drifted_corpus(binary_name, true);

    assert!(
        !status.success(),
        "{binary_name} stayed green with a drifted corpus under CI — the \
         pin gate would let an unverified invariant pass; stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains(&format!("[fail] {binary_name}: corpus drift")),
        "{binary_name} failed under CI for a reason other than the pin gate; \
         stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains(&format!("[skip] {binary_name}: corpus drift")),
        "{binary_name} printed a skip marker under CI instead of failing loud; \
         stderr:\n{stderr}"
    );
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn absent_corpus_skips_with_the_marker_and_stays_green_locally(#[case] binary_name: &str) {
    let (stdout, stderr, status) = run_without_corpus(binary_name, false);

    assert!(
        status.success(),
        "{binary_name} must stay green on an unseeded local machine \
         (exit {:?}); stderr:\n{stderr}",
        status.code()
    );
    assert!(
        stdout.contains("test result: ok"),
        "{binary_name} did not report a green test summary; stdout:\n{stdout}"
    );
    assert!(
        stderr.contains(&format!("[skip] {binary_name}: local corpus not found at ")),
        "{binary_name} skipped corpus tests without the shared absence marker; \
         stderr:\n{stderr}"
    );
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn absent_corpus_fails_loud_in_ci(#[case] binary_name: &str) {
    let (stdout, stderr, status) = run_without_corpus(binary_name, true);

    assert!(
        !status.success(),
        "{binary_name} stayed green without a corpus under CI — the artifact \
         unpack must be loud, not a skip; stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains(&format!("[fail] {binary_name}: corpus not found at ")),
        "{binary_name} failed under CI for a reason other than the missing corpus; \
         stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains(&format!("[skip] {binary_name}: local corpus not found at ")),
        "{binary_name} printed a skip marker under CI instead of failing loud; \
         stderr:\n{stderr}"
    );
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
#[rstest]
#[case::components("kanji_components_audit")]
#[case::translation("translation_smoke")]
#[case::dictionary("dictionary_data_audit")]
#[case::tokenizer("tokenizer_audit")]
#[case::well_known("well_known_sets_audit")]
fn other_corpus_consumers_skip_locally_and_fail_in_ci(#[case] binary_name: &str) {
    let (stdout, stderr, status) = run_without_corpus(binary_name, false);
    assert!(
        status.success() && stdout.contains("test result: ok"),
        "{binary_name} must stay green on an unseeded local machine; \
         stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains("[skip]"),
        "{binary_name} produced no corpus skip marker locally; stderr:\n{stderr}"
    );

    let (stdout, stderr, status) = run_without_corpus(binary_name, true);
    assert!(
        !status.success(),
        "{binary_name} stayed green without a corpus under CI; \
         stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stderr.contains("[fail]") && stderr.contains("corpus not found at "),
        "{binary_name} failed under CI for a reason other than the missing corpus; \
         stderr:\n{stderr}"
    );
}

#[rstest]
#[case::near_miss("near_miss_coverage")]
#[case::regression("grammar_regression_checks")]
#[case::migration("grammar_migration")]
fn unreadable_corpus_fails_loud_in_both_modes(#[case] binary_name: &str) {
    // A directory at grammar_v3.json is present but unreadable — a seed bug
    // must never degrade into a green run, locally or in CI.
    for ci in [false, true] {
        let (stdout, stderr, status) = run_with_eisdir_corpus(binary_name, ci);

        assert!(
            !status.success(),
            "{binary_name} stayed green with an unreadable corpus (ci={ci}); \
             stdout:\n{stdout}\nstderr:\n{stderr}"
        );
        assert!(
            stderr.contains("cannot read grammar store at "),
            "{binary_name} failed for a reason other than the unreadable corpus \
             (ci={ci}); stderr:\n{stderr}"
        );
    }
}
