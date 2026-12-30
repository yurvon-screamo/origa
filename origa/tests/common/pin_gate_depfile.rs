//! Parse the cargo depfile beside a corpus test binary.
//!
//! Cargo writes rules whose right-hand sides list the test target's inputs
//! (often repeated), followed by empty phony rules and `# env-dep:` trailers.
//! Relative inputs are based on the workspace root, not the test process cwd.
//! A depfile from which no input is parsed must fail: treating it as "no
//! inputs" would silently mark the binary fresh, the same class of defect
//! as a guard that goes green without checking its input.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::path::{Path, PathBuf};

pub(crate) fn require_inputs(source: &str, workspace: &Path, context: &str) -> Vec<PathBuf> {
    let joined = source.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut inputs = Vec::new();
    for line in joined.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((_, right_hand_side)) = line.split_once(": ") else {
            continue;
        };
        for token in right_hand_side.split_whitespace() {
            let raw = PathBuf::from(token);
            let path = if raw.is_absolute() {
                raw
            } else {
                workspace.join(raw)
            };
            if !inputs.contains(&path) {
                inputs.push(path);
            }
        }
    }
    assert!(
        !inputs.is_empty(),
        "no inputs parsed for {context} — the depfile is truncated or cargo changed its format; \
         force-rebuild the corpus suite if the file is broken, or fix this parser if the format \
         changed. Treating it as fresh would disable the staleness check silently"
    );
    inputs
}

#[cfg(test)]
mod tests {
    use super::require_inputs;
    use rstest::rstest;
    use std::path::{Path, PathBuf};

    #[rstest]
    #[case::plain_rule("out: origa/tests/a.rs", "origa/tests/a.rs")]
    #[case::wrapped_rule("out: \\\n  origa/tests/a.rs", "origa/tests/a.rs")]
    #[case::absolute_input("out: /abs/origa/tests/a.rs", "/abs/origa/tests/a.rs")]
    #[case::duplicate_rules("out: origa/tests/a.rs\nout2: origa/tests/a.rs", "origa/tests/a.rs")]
    fn require_inputs_extracts_the_rule_right_hand_side(
        #[case] source: &str,
        #[case] expected: &str,
    ) {
        let base = Path::new("root");
        let inputs = require_inputs(source, base, "test depfile");
        let expected = if Path::new(expected).is_absolute() {
            PathBuf::from(expected)
        } else {
            base.join(expected)
        };
        assert_eq!(inputs, vec![expected]);
    }

    #[test]
    fn require_inputs_ignores_targets_and_env_dep_trailers() {
        // Arrange
        // The comment line contains `: ` on purpose: only the `#` rule skips it.
        let source = "out: origa/tests/a.rs\noriga/tests/a.rs:\n\
                      # env-dep:VAR=1: ignored/path.rs\n";

        // Act
        let inputs = require_inputs(source, Path::new("root"), "test depfile");

        // Assert
        assert_eq!(inputs, vec![Path::new("root/origa/tests/a.rs")]);
    }

    #[rstest]
    #[case::empty_file("")]
    #[case::target_only("out:")]
    #[case::only_trailer("out:\n# env-dep:VAR=1")]
    #[should_panic(expected = "no inputs parsed")]
    fn require_inputs_rejects_unrecognized_depfiles(#[case] source: &str) {
        require_inputs(source, Path::new("root"), "test depfile");
    }
}
