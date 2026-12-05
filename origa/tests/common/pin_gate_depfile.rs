//! Parse the cargo depfile beside a corpus test binary.
//!
//! Cargo writes one rule whose right-hand side lists the test target's
//! inputs, followed by empty phony rules and `# env-dep:` trailers. Relative
//! inputs are based on the workspace root, not the test process cwd.
//! A depfile from which no input is parsed must fail: treating it as "no
//! inputs" would silently mark the binary fresh, the same class of defect
//! as a guard that goes green without checking its input.

use std::path::{Path, PathBuf};

pub(crate) fn require_inputs(source: &str, workspace: &Path) -> Vec<PathBuf> {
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
        "no inputs parsed from the depfile — format changed or file is malformed; \
         treating it as fresh would disable the staleness check silently"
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
    fn require_inputs_extracts_the_rule_right_hand_side(
        #[case] source: &str,
        #[case] expected: &str,
    ) {
        let base = Path::new("root");
        let inputs = require_inputs(source, base);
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
        let source = "out: origa/tests/a.rs\noriga/tests/a.rs:\n# env-dep:VAR=1\n";

        // Act
        let inputs = require_inputs(source, Path::new("root"));

        // Assert
        assert_eq!(inputs, vec![Path::new("root/origa/tests/a.rs")]);
    }

    #[rstest]
    #[case::target_only("out:")]
    #[case::only_trailer("out:\n# env-dep:VAR=1")]
    #[should_panic(expected = "no inputs parsed")]
    fn require_inputs_rejects_unrecognized_depfiles(#[case] source: &str) {
        require_inputs(source, Path::new("root"));
    }
}
