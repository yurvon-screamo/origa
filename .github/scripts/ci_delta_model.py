"""The lightweight CI delta model: paths, classes, components, flags.

Pure functions over the `ci.yml` component filters: which paths match a
filter (dorny/paths-filter semantics), which components and delta
classes a file set produces, how a `run_*` output expression evaluates
for a simulated event (`Case`), and which flags the classes skip. The
model knows no job structure beyond the `changes` job; contracts over
jobs live in ci_delta_contract, scenario pins in ci_delta_scenarios.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Sequence

import yaml

from ci_expr import eval_bool
from classify_push_delta import PushFacts

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"

CLASS_FILTERS = ("changed", "tests", "docs_md")
PUSH_CLASS_GUARD = "steps.push_class.outputs.tests_only != 'true'"
HEAVY_FLAGS = (
    "run_macos_check",
    "run_ios_check",
    "run_e2e_build",
    "run_e2e",
    "run_build_tauri",
    "run_build_macos",
    "run_android_smoke",
    "run_docker_landing",
    "run_docker_ui",
    "run_cargo_audit",
)
DOCS_EXTRA_FLAGS = (
    "run_cdn_download",
    "run_test",
    "run_wasm_test",
    "run_python_tests",
)
KEEP_RUNNING = ("run_lint", "run_e2e_matrix_guard", "run_changelog")

PR_ONLY_FLAGS: tuple[str, ...] = ()
JOB_OVERRIDES = {
    "run_macos_check": "macos-check",
    "run_ios_check": "ios-check",
    "run_e2e": "e2e",
    "run_docker_landing": "docker-build-landing",
    "run_docker_ui": "docker-build-ui",
}
ALL_COMPONENTS = set(
    "core wasm e2e tauri landing utils tts python ci changelog".split()
)


def job_for(flag: str) -> str:
    return JOB_OVERRIDES.get(flag, flag.removeprefix("run_").replace("_", "-"))


COMPONENT = re.compile(r"steps\.components\.outputs\.([a-z0-9_]+) == 'true'")
CLASS_GUARD = re.compile(
    r"steps\.(?:delta_class|push_class)\.outputs\.([a-z_]+) != 'true'"
)


def workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def filters() -> dict[str, list[str]]:
    steps = workflow()["jobs"]["changes"]["steps"]
    detectors = [s for s in steps if s.get("id") == "components"]
    assert len(detectors) == 1, "expected one component detector in changes"
    return yaml.safe_load(detectors[0]["with"]["filters"])


def matches_pattern(path: str, pattern: str) -> bool:
    """Picomatch semantics for the patterns used here: * stays in a segment, ** crosses segments."""
    if pattern == "**":
        return True
    segments = pattern.split("/")

    def part(segment: str, terminal: bool = False) -> str:
        if segment == "**":
            return ".*" if terminal else "(?:[^/]+/)*"
        return re.escape(segment).replace(r"\*", "[^/]*")

    regex = ""
    for segment in segments[:-1]:
        regex += part(segment) if segment == "**" else part(segment) + "/"
    return re.fullmatch(regex + part(segments[-1], terminal=True), path) is not None


def matches_any(path: str, patterns: Sequence[str]) -> bool:
    # Final-exclusion model of dorny/paths-filter `some-with-excludes`:
    # some positive pattern matches and no negated pattern matches,
    # regardless of order. check_quantifier refuses every configuration
    # this model cannot represent exactly (uwuwu#2868).
    included = any(
        matches_pattern(path, pattern)
        for pattern in patterns
        if not pattern.startswith("!")
    )
    excluded = any(
        matches_pattern(path, pattern[1:])
        for pattern in patterns
        if pattern.startswith("!")
    )
    return included and not excluded


def predicate_quantifier(wf: dict) -> str:
    """The components step's quantifier; absent or empty is the action default."""
    steps = wf["jobs"]["changes"]["steps"]
    detectors = [s for s in steps if s.get("id") == "components"]
    assert len(detectors) == 1, "expected one component detector in changes"
    value = str(detectors[0].get("with", {}).get("predicate-quantifier") or "")
    return value or "some"


def check_quantifier(wf: dict, all_filters: dict[str, list[str]]) -> None:
    """Refuse quantifier pairings matches_any cannot model.

    Under the action default ('some') a negated pattern is an inverted
    matcher, true for every path outside the mask — the e2e filter was
    true on every PR (uwuwu#2868). An unknown value is refused the same
    way the action refuses it, and 'every' (AND of all patterns) is
    outside this workflow's OR-filter design.
    """
    quantifier = predicate_quantifier(wf)
    assert quantifier in ("some", "every", "some-with-excludes"), (
        f"unknown predicate-quantifier {quantifier!r}: the action refuses "
        "unknown values, this guard mirrors it"
    )
    assert quantifier != "every", (
        "predicate-quantifier 'every' is refused: component filters are "
        "OR lists of patterns, not AND"
    )
    if quantifier == "some-with-excludes":
        return
    for name, patterns in all_filters.items():
        negated = [p for p in patterns if p.startswith("!")]
        assert not negated, (
            f"filter {name}: negated patterns {negated} require "
            "predicate-quantifier 'some-with-excludes' on the components "
            f"step (got {quantifier!r})"
        )


def quantifier_step(value: str | None) -> dict:
    """Synthetic components step; None means the input is absent."""
    with_block = {} if value is None else {"predicate-quantifier": value}
    return {"jobs": {"changes": {"steps": [{"id": "components", "with": with_block}]}}}


def check_quantifier_model() -> None:
    """Pin every refusal branch of check_quantifier on synthetic steps.

    The refused cases use plain (negation-free) filters where only one
    assert can fire, so a typo inside a condition cannot hide behind
    another branch's refusal.
    """
    plain = {"probe": ["x/**"]}
    negating = {"probe": ["x/**", "!x/docs/**"]}
    assert predicate_quantifier(quantifier_step(None)) == "some"
    assert predicate_quantifier(quantifier_step("")) == "some"
    check_quantifier(quantifier_step(None), plain)
    check_quantifier(quantifier_step("some-with-excludes"), negating)
    refused = (
        (quantifier_step("evry"), plain),
        (quantifier_step("every"), plain),
        (quantifier_step("some"), negating),
    )
    for wf, filters in refused:
        try:
            check_quantifier(wf, filters)
        except AssertionError:
            continue
        raise AssertionError(f"quantifier step must be refused: {wf}")


def components_for(files: Sequence[str], all_filters: dict[str, list[str]]) -> set[str]:
    return {
        name
        for name, patterns in all_filters.items()
        if name not in CLASS_FILTERS
        and any(matches_any(path, patterns) for path in files)
    }


def classes_for(
    files: Sequence[str], all_filters: dict[str, list[str]]
) -> dict[str, bool]:
    changed = sum(matches_any(path, all_filters["changed"]) for path in files)
    return {
        "tests_only": changed != 0
        and changed == sum(matches_any(p, all_filters["tests"]) for p in files),
        "docs_only": changed != 0
        and changed == sum(matches_any(p, all_filters["docs_md"]) for p in files),
    }


@dataclass(frozen=True)
class Case:
    """One simulated event: files in the PR diff, expected classes and guards."""

    name: str
    files: tuple[str, ...]
    classes: dict[str, bool] = field(default_factory=dict)
    push: PushFacts = field(default_factory=PushFacts)
    api: dict[str, object] | None = None
    expected_light: bool = False
    counts: tuple[str, str] = ("1", "1")
    is_sync: bool = True
    first_attempt: bool = True
    is_pr: bool = True
    expect_components: set[str] | None = None
    expect_flags: dict[str, bool] = field(default_factory=dict)


def evaluate(
    expr: str, components: set[str], classes: dict[str, bool], case: Case
) -> bool:
    text = str(expr).strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    text = re.sub(
        r"github\.event_name == 'pull_request'",
        "True" if case.is_pr else "False",
        text,
    )
    text = re.sub(
        r"github\.event_name != 'pull_request'",
        "False" if case.is_pr else "True",
        text,
    )
    text = COMPONENT.sub(lambda m: str(m.group(1) in components), text)
    text = CLASS_GUARD.sub(lambda m: str(not classes.get(m.group(1), False)), text)
    text = re.sub(r"github\.actor != 'dependabot\[bot\]'", "True", text)
    unknown = re.sub(r"[\s()&|]|True|False", "", text)
    assert not unknown, f"unparsed expression tokens: {unknown}"
    return eval_bool(text.replace("&&", " and ").replace("||", " or "))


def check_model() -> None:
    """Pin the final-exclusion model directly, independent of the workflow."""
    assert not matches_any("x/docs/a", ["x/**", "!x/docs/**", "x/docs/a"])
    assert not matches_any("x/docs/a", ["!x/docs/**", "x/**"])
    assert matches_any("x/b", ["!x/docs/**", "x/**"])
    assert not matches_any("elsewhere/b", ["x/**", "!x/docs/**"])
