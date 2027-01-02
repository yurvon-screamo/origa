"""Structural check for the lightweight CI delta classes.

The class predicate lives in `changes`: all changed files must match a
test or agent-doc filter, so a mixed diff keeps the full matrix. The
check parses the workflow instead of trusting a copy of the expression,
then simulates files -> components -> counts -> run_* -> job result.
"""

from __future__ import annotations

import ast
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field, replace
from pathlib import Path, PurePosixPath
from typing import Sequence

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ci_expr import eval_bool  # noqa: E402
from check_filtered_needs import IF_EXCEPTIONS, check_filtered_needs, flag_from_if  # noqa: E402
from classify_push_delta import (  # noqa: E402
    PushFacts,
    collect,
    decide,
    inputs_from_env,
    run,
)

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"
GATE_COMPLETENESS = REPO_ROOT / ".github" / "scripts" / "check_gate_completeness.py"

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
# No PR-only flags since the Screen Examiner left CI (owner order,
# 2026-12-17, uwuwu#2647): the examiner job and its nightly workflow
# are gone; every remaining flag forces a full run off-PR.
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
# A repo script named anywhere in a `run:`: also behind a variable prefix
# such as `$GITHUB_WORKSPACE/`, or inside a `docker run` command line. The
# path must start a token, so `translator/scripts/x.py` is not cut into a
# `scripts/` tail. Not seen: python modules started by a shell wrapper
# (`.sh`) or through `-m`.
STEP_SCRIPT = re.compile(
    r"(?<![\w./-])(?:\$[\w{}]+/)?((?:\.github|scripts)/[\w/]+\.py)"
)
COMPONENT_ROOTS = {"origa", "origa_ui", "end2end"}
REPO = "yurvon-screamo/origa"
BEFORE = "1" * 40
AFTER = "2" * 40
BASE_START = "3" * 40
BASE_NOW = "4" * 40
GATE_AT = "2026-12-08T01:45:41Z"
CREATED_AT = "2026-12-08T01:32:11Z"
RERUN_AT = "2026-12-08T01:58:57Z"


def commits_path(at: str) -> str:
    return f"/repos/{REPO}/commits?sha=master&until={at}&per_page=1"


PATHS = {
    "gate": f"/repos/{REPO}/commits/{BEFORE}/check-runs?per_page=100",
    "run": f"/repos/{REPO}/actions/runs/100",
    "start": commits_path(CREATED_AT),
    "rerun": commits_path(RERUN_AT),
    "completion": commits_path(GATE_AT),
    "ref": f"/repos/{REPO}/git/ref/heads/master",
    "compare": f"/repos/{REPO}/compare/{BEFORE}...{AFTER}",
}
PUSH_IF = " ".join(
    (
        "github.event_name == 'pull_request' &&",
        "github.event.action == 'synchronize' &&",
        "github.run_attempt == 1",
    )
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


def tracked_files() -> list[str]:
    result = subprocess.run(
        ["git", "ls-files"], cwd=REPO_ROOT, capture_output=True, text=True, check=True
    )
    return result.stdout.splitlines()


def is_test_like(path: str) -> bool:
    parts = PurePosixPath(path).parts
    if not parts or parts[0] not in COMPONENT_ROOTS:
        return False
    name = parts[-1]
    return (
        name == "tests.rs"
        or name.endswith("_tests.rs")
        or name.endswith(".test.ts")
        or "tests" in parts
    )


def is_doc_like(path: str) -> bool:
    # Component-tree markdown, plus root-level markdown other than the
    # root READMEs (uwuwu#3083): the landing SSR tests pin README*.md,
    # so those keep the full matrix. A lone root .md changes no component.
    parts = PurePosixPath(path).parts
    if not parts or not parts[-1].endswith(".md"):
        return False
    if len(parts) == 1:
        return not parts[0].startswith("README")
    return parts[0] in COMPONENT_ROOTS


def check_census(all_filters: dict[str, list[str]]) -> None:
    files = tracked_files()
    assert matches_any(".github/workflows/ci.yml", all_filters["changed"]), (
        "the denominator filter must cover dot paths"
    )
    for path in files:
        assert matches_any(path, all_filters["changed"]), f"denominator misses {path}"
        tests = matches_any(path, all_filters["tests"])
        docs = matches_any(path, all_filters["docs_md"])
        assert tests == is_test_like(path), f"test class wrong for {path}"
        assert docs == is_doc_like(path), f"docs class wrong for {path}"


def imported_names(tree: ast.AST) -> list[str]:
    """Absolute module names an import statement names; relative ones skip."""
    names: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.extend(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            names.append(node.module)
    return names


def sibling_modules(folder: str, name: str, tracked: set[str]) -> list[str]:
    """Tracked files an absolute import resolves to next to the importer."""
    stem = f"{folder}/{name.replace('.', '/')}"
    found = []
    for candidate in (f"{stem}.py", f"{stem}/__init__.py"):
        if candidate in tracked:
            found.append(candidate)
    return found


def python_closure(entry: str, tracked: set[str]) -> list[str]:
    """Repo-local modules `entry` imports, directly or through each other.

    A module name resolves against the importing file's directory only:
    that is how the CI scripts import their siblings (`sys.path` is the
    script directory). Third-party and stdlib names resolve to nothing.
    """
    seen: list[str] = []
    stack = [entry]
    while stack:
        path = stack.pop()
        if path in seen:
            continue
        seen.append(path)
        source = (REPO_ROOT / path).read_text(encoding="utf-8")
        folder = path.rsplit("/", 1)[0]
        for name in imported_names(ast.parse(source)):
            stack.extend(sibling_modules(folder, name, tracked))
    return seen


def job_flag(job: str, spec: dict) -> str | None:
    """The single run_* flag gating `job`; None when no flag can skip it.

    A job without an `if` always runs. A composite `if` is refused unless
    the job is pinned in `check_filtered_needs.IF_EXCEPTIONS`.
    """
    if not str(spec.get("if") or "").strip():
        return None
    try:
        return flag_from_if(job, spec.get("if", ""))
    except AssertionError:
        if job in IF_EXCEPTIONS:
            return None
        raise


def check_step_inputs(wf: dict, all_filters: dict[str, list[str]]) -> None:
    """Every module a CI step script imports must switch its own job on.

    A job gated by `run_x` runs a repo script; the script's import closure
    is the job's input. A closure file that no component matches (a
    component that alone turns `run_x` on) can change on a PR where the
    job legally skips: the logic reaches master unexecuted (uwuwu#3343).
    Jobs without an `if` always run and are not checked; the pinned
    composite-`if` jobs of `check_filtered_needs` are skipped by name.
    """
    components = {
        name: patterns
        for name, patterns in all_filters.items()
        if name not in CLASS_FILTERS
    }
    tracked = set(tracked_files())
    plain = Case("plain", ())
    checked = 0
    for job, spec in wf["jobs"].items():
        if job == "changes" or not spec.get("steps"):
            continue
        if job_flag(job, spec) is None:
            continue
        flag = job_flag(job, spec)
        enabling = {
            name
            for name in components
            if evaluate(wf["jobs"]["changes"]["outputs"][flag], {name}, {}, plain)
        }
        for step in spec["steps"]:
            for entry in STEP_SCRIPT.findall(str(step.get("run") or "")):
                for path in python_closure(entry, tracked):
                    checked += 1
                    witness = [
                        name for name in enabling if matches_any(path, components[name])
                    ]
                    assert witness, (
                        f"{job}: {entry} imports {path}, which no component "
                        f"enabling {flag} matches"
                    )
    assert checked, "no step scripts found: the pin lost its subjects"


def check_model() -> None:
    """Pin the final-exclusion model directly, independent of the workflow."""
    assert not matches_any("x/docs/a", ["x/**", "!x/docs/**", "x/docs/a"])
    assert not matches_any("x/docs/a", ["!x/docs/**", "x/**"])
    assert matches_any("x/b", ["!x/docs/**", "x/**"])
    assert not matches_any("elsewhere/b", ["x/**", "!x/docs/**"])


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


def check_contract(wf: dict) -> None:
    outputs = wf["jobs"]["changes"]["outputs"]
    assert "tests_only" in outputs and "docs_only" in outputs
    permissions = wf["jobs"]["changes"]["permissions"]
    assert permissions.get("checks") == "read", (
        "push classifier cannot read CI Gate without checks: read"
    )
    assert permissions.get("actions") == "read", (
        "push classifier cannot read the green run creation without actions: read"
    )
    steps = wf["jobs"]["changes"]["steps"]
    classifiers = [s for s in steps if s.get("id") == "delta_class"]
    assert len(classifiers) == 1, "the delta_class step must be the class source"
    script = str(classifiers[0].get("run") or "")
    for token in (
        '"$CHANGED_COUNT" != "0"',
        '"$CHANGED_COUNT" = "$TESTS_COUNT"',
        '"$CHANGED_COUNT" = "$DOCS_MD_COUNT"',
        '>> "$GITHUB_OUTPUT"',
    ):
        assert token in script, f"classifier lost its predicate: {token}"

    assert "push_tests_only" not in outputs, "unused job output must not be exported"
    push_steps = [s for s in steps if s.get("id") == "push_files"]
    assert len(push_steps) == 1, "the push_files step must be the delta source"
    push = push_steps[0]
    push_with = push.get("with", {})
    assert push_with.get("token") == "", "push delta must use git diff, not the PR API"
    assert push_with.get("base") == "${{ github.event.before }}", (
        "push delta must start at the previous head"
    )
    assert "ref" not in push_with, (
        "ref is ignored on PR events; checkout the head instead"
    )
    components_step = next(s for s in steps if s.get("id") == "components")
    full_filters = yaml.safe_load(components_step["with"]["filters"])
    push_filters = yaml.safe_load(str(push_with.get("filters") or ""))
    assert set(push_filters) == {"changed", "tests"}, (
        "push delta only needs the denominator and the test filter"
    )
    for name in ("changed", "tests"):
        assert push_filters[name] == full_filters[name], (
            f"push delta {name} filter drifted from components"
        )
    for step_id in ("push_head", "push_files", "push_class"):
        matched = [s for s in steps if s.get("id") == step_id]
        assert len(matched) == 1, f"expected one {step_id} step"
        step_if = " ".join(str(matched[0].get("if") or "").split())
        assert step_if == PUSH_IF, f"{step_id}: unexpected step guard: {step_if}"
    head_with = next(s for s in steps if s.get("id") == "push_head")["with"]
    assert head_with.get("ref") == "${{ github.event.after }}", (
        "checkout must land on the pushed head; PR GITHUB_SHA is the merge commit"
    )
    classifier = next(s for s in steps if s.get("id") == "push_class")
    assert classifier.get("run") == "python3 .github/scripts/classify_push_delta.py", (
        "all API collection must live in the classifier, not in shell glue"
    )
    classifier_env = classifier.get("env", {})
    assert classifier_env.get("BASE_REF") == "${{ github.event.pull_request.base.ref }}"
    assert classifier_env.get("GH_TOKEN") == "${{ github.token }}"
    expected_env = {
        "PUSH_CHANGED_COUNT": "${{ steps.push_files.outputs.changed_count }}",
        "PUSH_TESTS_COUNT": "${{ steps.push_files.outputs.tests_count }}",
        "BEFORE": "${{ github.event.before }}",
        "AFTER": "${{ github.event.after }}",
    }
    for key, value in expected_env.items():
        assert classifier_env.get(key) == value, f"{key}: wrong source in workflow"
    assert "BASE_SHA" not in classifier_env, (
        "event base.sha is stale on synchronize; use the branch ref instead"
    )
    assert classifier.get("continue-on-error") is not True, (
        "push_class failures must be red, never a silent full matrix"
    )

    for flag, expr in outputs.items():
        if flag.startswith("run_"):
            has_guard = PUSH_CLASS_GUARD in str(expr)
            assert has_guard == (flag in HEAVY_FLAGS), (
                f"{flag}: push guard must be present only on heavy flags"
            )
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    assert '== "skipped" && "$run" == "false"' in gate, (
        "the gate must accept skipped only with run=false"
    )
    assert "always()" in str(wf["jobs"]["check"].get("if")), "gate lost if: always()"


def fake_fetch(api: dict[str, object]):
    def fetch(path: str) -> object:
        if path not in api:
            raise AssertionError(f"unexpected API call: {path}")
        return api[path]

    return fetch


def gate_stub(conclusion: str, at: str) -> dict[str, str]:
    return {
        "name": "CI Gate",
        "status": "completed",
        "conclusion": conclusion,
        "completed_at": at,
        "details_url": f"https://github.com/{REPO}/actions/runs/100/job/1",
    }


def api_fixture(options: dict | None = None) -> dict[str, object]:
    opts = options or {}
    created_at = opts.get("created_at", CREATED_AT)
    rerun_at = opts.get("rerun_at", CREATED_AT)
    api: dict[str, object] = {
        PATHS["gate"]: {
            "check_runs": opts.get("gates") or [gate_stub("success", GATE_AT)]
        },
        PATHS["run"]: {"created_at": created_at, "run_started_at": rerun_at},
        commits_path(created_at): [{"sha": opts.get("created_sha", BASE_START)}],
        commits_path(GATE_AT): [{"sha": opts.get("completion_sha", "5" * 40)}],
        PATHS["ref"]: {"object": {"sha": opts.get("now_sha", BASE_NOW)}},
        PATHS["compare"]: {"behind_by": opts.get("behind", 0)},
    }
    if rerun_at != created_at:
        api[commits_path(rerun_at)] = [{"sha": opts.get("rerun_sha", BASE_START)}]
    for path in opts.get("fail", ()):
        api.pop(path)
    return api


def check_scenario(wf: dict, all_filters: dict[str, list[str]], case: Case) -> None:
    files = case.files
    classes = classes_for(files, all_filters)
    assert classes == case.classes, f"{case.name}: class mismatch: {classes}"
    denominator = sum(matches_any(path, all_filters["changed"]) for path in files)
    assert denominator == len(files), f"{case.name}: denominator filter misses a file"
    # Execute the real guard logic; skipped steps leave the output empty,
    # which is the full-matrix default.
    if case.is_pr and case.is_sync and case.first_attempt:
        if case.api is None:
            light, _ = decide(case.push)
        else:
            inputs = {
                "repo": REPO,
                "base_ref": "master",
                "before": BEFORE,
                "after": AFTER,
                "changed_count": case.counts[0],
                "tests_count": case.counts[1],
            }
            facts, _ = collect(inputs, fake_fetch(case.api))
            light, _ = decide(facts)
    else:
        light = False
    assert light is case.expected_light, (
        f"{case.name}: push decision {light} != expected {case.expected_light}"
    )
    effective = dict(classes)
    effective["tests_only"] = classes["tests_only"] or light
    outputs = wf["jobs"]["changes"]["outputs"]
    skipped = set()
    if effective["tests_only"]:
        skipped.update(HEAVY_FLAGS)
    if effective["docs_only"]:
        skipped.update(HEAVY_FLAGS + DOCS_EXTRA_FLAGS)
    components = components_for(files, all_filters)
    if case.expect_components is not None:
        assert components == case.expect_components, (
            f"{case.name}: components {sorted(components)} != "
            f"expected {sorted(case.expect_components)}"
        )
    for flag, expected in case.expect_flags.items():
        actual = evaluate(outputs[flag], components, effective, case)
        assert actual is expected, (
            f"{case.name}: {flag} = {actual}, expected {expected}"
        )
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING:
        base = evaluate(
            outputs[flag], components, {"tests_only": False, "docs_only": False}, case
        )
        actual = evaluate(outputs[flag], components, effective, case)
        expected = False if flag in skipped else base
        assert actual is expected, (
            f"{case.name}: {flag} = {actual}, expected {expected}"
        )
    for flag in PR_ONLY_FLAGS:
        # No delta-class exclusions by design: the class must never
        # change a PR-only flag (see the constant's comment).
        base = evaluate(
            outputs[flag], components, {"tests_only": False, "docs_only": False}, case
        )
        actual = evaluate(outputs[flag], components, effective, case)
        assert actual is base, (
            f"{case.name}: {flag} = {actual}, expected {base} (class-independent)"
        )


def check_wiring(wf: dict) -> None:
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING + PR_ONLY_FLAGS:
        job = job_for(flag)
        assert job in wf["jobs"], f"no job for {flag}"
        if_wf = str(wf["jobs"][job].get("if"))
        assert if_wf.count(flag) == 1, f"{job} must read only its own flag"
        assert re.search(r'gate "' + job + r'".*?outputs\.' + flag, gate), (
            f"{job}: gate assertion must use {flag}"
        )
    outputs = wf["jobs"]["changes"]["outputs"]
    non_pr = Case("non-PR", (), is_pr=False)
    for flag in outputs:
        if flag.startswith("run_"):
            result = evaluate(
                outputs[flag],
                ALL_COMPONENTS,
                {"tests_only": False, "docs_only": False},
                non_pr,
            )
            if flag in PR_ONLY_FLAGS:
                assert result is False, (
                    f"{flag}: PR-only by design, non-PR must stay off"
                )
            else:
                assert result, f"{flag}: non-PR events must force a full run"


def check_runner() -> None:
    """Execute the env mapping, output and log paths, not just the decision."""
    env = {
        "GITHUB_REPOSITORY": REPO,
        "BASE_REF": "master",
        "BEFORE": BEFORE,
        "AFTER": AFTER,
        "PUSH_CHANGED_COUNT": "1",
        "PUSH_TESTS_COUNT": "2",
    }
    assert inputs_from_env(env) == {
        "repo": REPO,
        "base_ref": "master",
        "before": BEFORE,
        "after": AFTER,
        "changed_count": "1",
        "tests_count": "2",
    }
    inputs = {
        "repo": REPO,
        "base_ref": "master",
        "before": BEFORE,
        "after": AFTER,
        "changed_count": "1",
        "tests_count": "1",
    }
    with tempfile.TemporaryDirectory() as directory:
        output = str(Path(directory) / "output")
        logs: list[str] = []
        assert run(
            inputs,
            output,
            fake_fetch(api_fixture({"now_sha": BASE_START})),
            logs.append,
        )
        assert Path(output).read_text() == "tests_only=true\n"
        assert logs[-1] == "push delta: test-only delta after a green head"

        broken = api_fixture({"fail": (PATHS["compare"],), "now_sha": BASE_START})
        failed_output = str(Path(directory) / "failed")
        failed_logs: list[str] = []
        assert not run(inputs, failed_output, fake_fetch(broken), failed_logs.append)
        assert Path(failed_output).read_text() == "tests_only=false\n"
        assert any("::warning::" in line for line in failed_logs)


def main() -> None:
    wf = workflow()
    all_filters = filters()
    assert set(CLASS_FILTERS).issubset(all_filters), "class filters disappeared"
    # First, before every scenario: a misconfigured quantifier must stop
    # the guard with its own message, not with a downstream scenario diff.
    check_quantifier(wf, all_filters)
    check_quantifier_model()
    check_model()
    check_contract(wf)
    check_census(all_filters)
    check_step_inputs(wf, all_filters)
    check_filtered_needs(wf, all_filters, CLASS_FILTERS, evaluate)

    rust_test = "origa/src/domain/knowledge/lesson_builder/tests.rs"
    prod_file = "origa/src/domain/knowledge/lesson_builder/mod.rs"
    test_class = {"tests_only": True, "docs_only": False}
    docs_class = {"tests_only": False, "docs_only": True}
    plain_class = {"tests_only": False, "docs_only": False}
    scenarios = (
        Case("rust tests", (rust_test,), test_class),
        Case(
            "wasm tests", ("origa_ui/src/loaders/example_loader_tests.rs",), test_class
        ),
        Case("e2e unit tests", ("end2end/shots/capture.test.ts",), test_class),
        Case(
            "wasm nested tests module",
            ("origa_ui/src/core/selftest/tests.rs",),
            test_class,
        ),
        Case("mixed diff", (rust_test, prod_file), plain_class),
        Case("e2e docs", ("end2end/AGENTS.md", "end2end/README.md"), docs_class),
        Case("core docs", ("origa/docs/glossary.md",), docs_class),
        Case("wasm docs", ("origa_ui/AGENTS.md",), docs_class),
        Case(
            "screenshot spec",
            ("end2end/screenshots-spec/capture.spec.ts",),
            plain_class,
        ),
        Case(
            "store screenshots only",
            (
                "end2end/documentation/features/home/screenshots/home--home--desktop--ru-RU.png",
                "end2end/documentation/inventory.toml",
            ),
            plain_class,
            expect_components={"store_shots"},
            expect_flags={
                "run_cdn_download": True,
                "run_python_tests": True,
                "run_lint": False,
            },
        ),
        Case(
            "plain python file",
            ("scripts/deploy_cdn.py",),
            plain_class,
            expect_components={"python"},
            expect_flags={
                "run_e2e": False,
                "run_e2e_build": False,
            },
        ),
        Case(
            "e2e code file",
            ("end2end/shots/capture.ts",),
            plain_class,
            expect_components={"e2e"},
        ),
        Case(
            "documentation frames plus python file",
            ("end2end/documentation/inventory.toml", "scripts/deploy_cdn.py"),
            plain_class,
            expect_components={"python", "store_shots"},
        ),
        Case(
            "documentation frames plus e2e code",
            (
                "end2end/documentation/inventory.toml",
                "end2end/shots/capture.ts",
            ),
            plain_class,
            expect_components={"e2e", "store_shots"},
        ),
        Case("root README", ("README.md",), plain_class),
        Case("root localized README", ("README.ko.md",), plain_class),
        Case("root AGENTS", ("AGENTS.md",), docs_class),
        Case("root DESIGN", ("DESIGN.md",), docs_class),
        Case("root non-markdown", ("notes.txt",), plain_class),
        Case(
            "changelog only",
            ("CHANGELOG.md",),
            docs_class,
            expect_flags={"run_changelog": True},
        ),
        Case("ci change", (".github/workflows/ci.yml",), plain_class),
        Case(
            "qlty config only",
            (".qlty/qlty.toml",),
            plain_class,
            expect_components={"ci"},
            expect_flags={"run_lint": True},
        ),
        Case("empty diff", (), plain_class),
    )

    # Push scenarios execute classify_push_delta.decide with injected facts;
    # glue scenarios below exercise collect() with injected API answers.
    green = PushFacts(
        before=BEFORE,
        after=AFTER,
        changed_count="1",
        tests_count="1",
        gate_conclusion="success",
        base_at_start=BASE_START,
        base_now=BASE_START,
        history_behind="0",
    )
    mixed = (rust_test, prod_file)
    step_wiring = ("end2end/bdd/steps/editing.ts",)
    push_scenarios = (
        Case("green head, test push", mixed, plain_class, green, True),
        Case("malformed sha", mixed, plain_class, replace(green, before="deadbeef")),
        Case("red head", mixed, plain_class, replace(green, gate_conclusion="failure")),
        Case(
            "neutral gate",
            mixed,
            plain_class,
            replace(green, gate_conclusion="neutral"),
        ),
        Case(
            "non-test push",
            step_wiring,
            classes_for(step_wiring, all_filters),
            replace(green, tests_count="0"),
        ),
        Case(
            "empty delta",
            mixed,
            plain_class,
            replace(green, changed_count="0", tests_count="0"),
        ),
        Case("base moved", mixed, plain_class, replace(green, base_now=BASE_NOW)),
        Case(
            "rewritten history", mixed, plain_class, replace(green, history_behind="2")
        ),
        Case(
            "gate unreadable",
            mixed,
            plain_class,
            replace(green, gate_error=True, gate_conclusion=""),
        ),
        Case(
            "base unreadable",
            mixed,
            plain_class,
            replace(green, base_error=True, base_at_start=""),
        ),
        Case(
            "compare unreadable",
            mixed,
            plain_class,
            replace(green, history_error=True, history_behind=""),
        ),
        Case(
            "rerun",
            mixed,
            plain_class,
            green,
            first_attempt=False,
        ),
        Case(
            "first push of PR",
            mixed,
            plain_class,
            green,
            is_sync=False,
        ),
    )
    # Glue scenarios inject API answers: current base comes from the branch
    # ref, "then" from the run's creation, not rerun start or gate completion.
    glue_scenarios = (
        Case(
            "base moved only before run",
            mixed,
            plain_class,
            api=api_fixture({"now_sha": BASE_START}),
            expected_light=True,
        ),
        Case(
            "base moved after green run",
            mixed,
            plain_class,
            api=api_fixture({"completion_sha": BASE_START, "now_sha": BASE_NOW}),
            expected_light=False,
        ),
        Case(
            "base moved during green run",
            mixed,
            plain_class,
            api=api_fixture({"completion_sha": BASE_NOW, "now_sha": BASE_NOW}),
            expected_light=False,
        ),
        Case(
            "attempt 2 gate, base moved in rerun window",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "rerun_at": RERUN_AT,
                    "created_sha": BASE_START,
                    "rerun_sha": BASE_NOW,
                    "now_sha": BASE_NOW,
                }
            ),
            expected_light=False,
        ),
        Case(
            "attempt 2 gate, base stable",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "rerun_at": RERUN_AT,
                    "rerun_sha": BASE_START,
                    "now_sha": BASE_START,
                }
            ),
            expected_light=True,
        ),
        Case(
            "two changed files, one test",
            mixed,
            plain_class,
            api=api_fixture({"now_sha": BASE_START}),
            counts=("2", "1"),
        ),
        Case(
            "gate API unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["gate"],), "now_sha": BASE_START}),
        ),
        Case(
            "oldest gate instead of latest",
            mixed,
            plain_class,
            api=api_fixture(
                {
                    "gates": [
                        gate_stub("success", "2026-12-08T01:00:00Z"),
                        gate_stub("failure", GATE_AT),
                    ],
                    "now_sha": BASE_START,
                }
            ),
        ),
        Case(
            "run creation unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["run"],), "now_sha": BASE_START}),
        ),
        Case(
            "base ref unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["ref"],), "now_sha": BASE_START}),
        ),
        Case(
            "compare unreadable",
            mixed,
            plain_class,
            api=api_fixture({"fail": (PATHS["compare"],), "now_sha": BASE_START}),
        ),
    )
    for case in scenarios + push_scenarios + glue_scenarios:
        check_scenario(wf, all_filters, case)

    check_wiring(wf)
    check_runner()
    result = subprocess.run(
        [sys.executable, str(GATE_COMPLETENESS)],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    print("Lightweight delta classes: contract and scenarios pass")


if __name__ == "__main__":
    main()
