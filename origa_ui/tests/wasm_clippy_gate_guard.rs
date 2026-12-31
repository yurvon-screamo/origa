//! Gate guard for the wasm-target clippy step in the CI `Lint` job (task
//! 20261109191924-oaxdtvh).
//!
//! The native clippy step is blind to `target_arch = "wasm32"` code: the
//! wasm-only modules and the `*_wasm_tests.rs` suites never compile on a host
//! target, so wasm-only lint debt was invisible to every gate and had to be
//! re-attributed by hand on each wasm-touching PR (#905, #903). The fix — a
//! `Run wasm clippy` step inside the `Lint` job — only works while the step
//! stays there: if it is deleted, moved to a job outside the CI gate, or run
//! without `-D warnings`, debt silently re-accumulates with no failing check
//! anywhere. These tests pin the step inside the `lint:` job block of
//! `.github/workflows/ci.yml` and compare its command by parsed arguments:
//! YAML folding, quoting, flag order and `-Dwarnings` spelling are layout,
//! not a weaker gate. A different target, missing `--all-targets`, missing
//! `--features csr` or non-denied warnings are semantic changes and go red.

#![cfg(not(target_arch = "wasm32"))]
// reads repo files; wasm-pack compiles this suite too
// reads repo files; wasm-pack compiles this suite too

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const EXPECTED_CLAUSES: [&str; 7] = [
    "cargo",
    "clippy",
    "target=wasm32-unknown-unknown",
    "package=origa_ui",
    "all-targets",
    "features=csr",
    "deny=warnings",
];

/// Body of the `lint:` job from `.github/workflows/ci.yml` (from its key to
/// the next top-level job key).
fn lint_job_block() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(".github")
        .join("workflows")
        .join("ci.yml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| *l == "    lint:")
        .unwrap_or_else(|| panic!("`lint:` job not found in {}", path.display()));
    let end_rel = lines[start + 1..]
        .iter()
        .position(|l| is_top_level_job_key(l))
        .unwrap_or_else(|| panic!("no job follows `lint:` in {}", path.display()));
    lines[start..=start + 1 + end_rel].join("\n")
}

/// Top-level job keys live at a 4-space indent in ci.yml (`    lint:`); job
/// bodies start at 8. A line indented exactly 4 spaces containing a `:` is a
/// job key.
fn is_top_level_job_key(line: &str) -> bool {
    line.starts_with("    ")
        && !line.starts_with("     ")
        && line.trim_end() != "    "
        && line[4..].contains(':')
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Value of the `run:` key of the named step, with YAML folded/literal
/// continuation lines joined. Layout only: no shell evaluation.
fn step_run_command(block: &str) -> String {
    let lines: Vec<&str> = block.lines().collect();
    let step = lines
        .iter()
        .position(|line| {
            let trimmed = line.trim();
            trimmed == "- name: Run wasm clippy" || trimmed == "name: Run wasm clippy"
        })
        .unwrap_or_else(|| panic!("`Run wasm clippy` step not found in the lint job"));
    let step_indent = indent(lines[step]);
    let run = (step + 1..lines.len())
        .find(|&index| {
            let line = lines[index];
            indent(line) > step_indent && line.trim_start().starts_with("run:")
        })
        .unwrap_or_else(|| panic!("`Run wasm clippy` step has no `run:` key"));
    let run_indent = indent(lines[run]);
    let mut value = lines[run]
        .trim_start()
        .strip_prefix("run:")
        .unwrap_or_default()
        .trim()
        .to_owned();
    for line in &lines[run + 1..] {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if indent(line) <= run_indent {
            break;
        }
        if !value.is_empty() {
            value.push(' ');
        }
        value.push_str(line.trim());
    }
    for header in [">-", ">", "|-", "|"] {
        if let Some(rest) = value.strip_prefix(header) {
            value = rest.trim().to_owned();
            break;
        }
    }
    if (value.starts_with('"') && value.ends_with('"'))
        || (value.starts_with('\'') && value.ends_with('\''))
    {
        value = value[1..value.len() - 1].to_owned();
    }
    if let Some((command, _)) = value.split_once(" #") {
        value = command.trim_end().to_owned();
    }
    value
}

/// Shell-like tokenization: whitespace separates arguments, quotes group
/// them, and escaped characters keep their literal value.
fn shell_argv(command: &str) -> Vec<String> {
    let mut argv = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut started = false;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(marker) if c == marker => quote = None,
            Some(_) => {
                current.push(c);
            },
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    started = true;
                },
                c if c.is_whitespace() => {
                    if started {
                        argv.push(std::mem::take(&mut current));
                        started = false;
                    }
                },
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                        started = true;
                    }
                },
                c => {
                    current.push(c);
                    started = true;
                },
            },
        }
    }
    if started {
        argv.push(current);
    }
    argv
}

/// Semantic clauses of the command, order-independent. Unknown arguments
/// (including `-A`, which would weaken `-D warnings`) are kept as clauses
/// and therefore fail the comparison.
fn command_clauses(command: &str) -> BTreeSet<String> {
    let argv = shell_argv(command);
    let mut clauses = BTreeSet::new();
    let mut index = 0;
    while index < argv.len() {
        let arg = argv[index].clone();
        let mut next = index + 1;
        let mut option_value = |short: &str, long: &str| -> Option<String> {
            if arg == short || arg == long {
                let value = argv.get(next)?.clone();
                next += 1;
                Some(value)
            } else {
                arg.strip_prefix(&format!("{long}=")).map(str::to_owned)
            }
        };
        let clause = match arg.as_str() {
            "cargo" | "clippy" => Some(arg.to_owned()),
            "--" => None,
            "--all-targets" => Some("all-targets".to_owned()),
            "-p" | "--package" => option_value("-p", "--package").map(|v| format!("package={v}")),
            "--target" => option_value("--target", "--target").map(|v| format!("target={v}")),
            "--features" => {
                option_value("--features", "--features").map(|v| format!("features={v}"))
            },
            "-D" => {
                let value = argv.get(next).cloned();
                next += 1;
                value.map(|v| format!("deny={v}"))
            },
            other if other.starts_with("--package=") => {
                Some(format!("package={}", &other["--package=".len()..]))
            },
            other if other.starts_with("--target=") => {
                Some(format!("target={}", &other["--target=".len()..]))
            },
            other if other.starts_with("--features=") => {
                Some(format!("features={}", &other["--features=".len()..]))
            },
            other if other.starts_with("-D") && other.len() > 2 => {
                Some(format!("deny={}", &other[2..]))
            },
            other => Some(format!("unexpected={other}")),
        };
        if let Some(clause) = clause {
            clauses.insert(clause);
        }
        index = next;
    }
    clauses
}

#[test]
fn wasm_clippy_step_stays_inside_the_lint_job() {
    let block = lint_job_block();
    assert!(
        block.contains("- name: Run wasm clippy"),
        "the `Run wasm clippy` step is gone from the Lint job — the only job wired \
         into the CI gate. Without it wasm-only lint debt is invisible to every check; \
         restore the step (see task 20261109191924-oaxdtvh)"
    );
}

#[test]
fn wasm_clippy_step_pins_target_features_and_denies_warnings() {
    let command = step_run_command(&lint_job_block());
    let clauses = command_clauses(&command);
    let expected: BTreeSet<String> = EXPECTED_CLAUSES.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(
        clauses, expected,
        "the wasm clippy step runs `{command}`; its parsed clauses are {clauses:?}, \
         expected {expected:?}. A weaker form (different target, missing \
         --all-targets/--features csr, or warnings not denied) re-opens the debt this \
         gate closes; restore the command"
    );
}

#[cfg(test)]
mod command_parse_tests {
    use super::{EXPECTED_CLAUSES, command_clauses, step_run_command};
    use rstest::rstest;
    use std::collections::BTreeSet;

    fn expected() -> BTreeSet<String> {
        EXPECTED_CLAUSES.iter().map(|s| (*s).to_owned()).collect()
    }

    #[rstest]
    #[case::plain(
        "run: cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings"
    )]
    #[case::folded(
        "run: >-\n  cargo clippy -p origa_ui\n  --target wasm32-unknown-unknown --all-targets\n  --features csr -- -D warnings\nnext: key"
    )]
    #[case::quoted(r#"run: "cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings""#)]
    fn layout_changes_keep_the_gate(#[case] run_block: &str) {
        let block = format!(
            "- name: Run wasm clippy\n    {}",
            run_block.replace('\n', "\n    ")
        );
        let command = step_run_command(&block);
        assert_eq!(command_clauses(&command), expected(), "command: {command}");
    }

    #[rstest]
    #[case::other_target("cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings".replace("wasm32-unknown-unknown", "x86_64-unknown-linux-gnu"))]
    #[case::no_all_targets(
        "cargo clippy -p origa_ui --target wasm32-unknown-unknown --features csr -- -D warnings"
    )]
    #[case::no_features(
        "cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets -- -D warnings"
    )]
    #[case::no_deny(
        "cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr"
    )]
    #[case::weakened(r#"cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings -A clippy::all"#)]
    #[case::other_crate(
        "cargo clippy -p origa --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings"
    )]
    fn weakened_command_breaks_the_gate(#[case] command: String) {
        assert_ne!(command_clauses(&command), expected(), "command: {command}");
    }

    #[test]
    fn dash_d_warnings_spelling_is_equivalent() {
        let command = "cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -Dwarnings";
        assert_eq!(command_clauses(command), expected());
    }

    #[test]
    fn flag_reordering_is_equivalent() {
        let command = "cargo clippy --all-targets --features csr -p origa_ui --target wasm32-unknown-unknown -- -D warnings";
        assert_eq!(command_clauses(command), expected());
    }
}
