"""Structural check for the lightweight CI delta classes.

The class predicate lives in `changes`: all changed files must match a
test or agent-doc filter, so a mixed diff keeps the full matrix. The
check parses the workflow instead of trusting a copy of the expression,
then simulates files -> components -> counts -> run_* -> job result.
"""

from __future__ import annotations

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
)
DOCS_EXTRA_FLAGS = (
    "run_cdn_download",
    "run_test",
    "run_wasm_test",
    "run_python_tests",
)
KEEP_RUNNING = ("run_lint", "run_e2e_matrix_guard")
JOB_OVERRIDES = {
    "run_macos_check": "macos-check",
    "run_ios_check": "ios-check",
    "run_e2e": "e2e",
    "run_docker_landing": "docker-build-landing",
    "run_docker_ui": "docker-build-ui",
}
ALL_COMPONENTS = set("core wasm e2e tauri landing utils tts python ci".split())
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
JOB_IF_FLAG = re.compile(r"needs\.changes\.outputs\.(run_[a-z0-9_]+)\s*==\s*'true'")
# Jobs whose `if` is not a single run_* flag are pinned as (job, expression)
# pairs. A drift in either half must fail, not silently escape the invariant.
IF_EXCEPTIONS = {
    "check": "always()",
    "e2e-report": "!cancelled() && needs.e2e.result != 'skipped'",
}
CLASS_STATES = (
    {"tests_only": False, "docs_only": False},
    {"tests_only": True, "docs_only": False},
    {"tests_only": False, "docs_only": True},
)


def workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def normalize_if(expr: str) -> str:
    text = " ".join(str(expr).split())
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    return text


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
    return any(matches_pattern(path, pattern) for pattern in patterns)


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
    parts = PurePosixPath(path).parts
    return len(parts) > 1 and parts[0] in COMPONENT_ROOTS and parts[-1].endswith(".md")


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


def flag_from_if(job: str, if_expr: str) -> str:
    text = normalize_if(if_expr)
    found = JOB_IF_FLAG.findall(text)
    assert len(found) == 1, f"{job}: expected one run_* flag in if: {text!r}"
    leftover = JOB_IF_FLAG.sub("", text).strip()
    assert not leftover, f"{job}: unknown if form: {text!r}"
    return found[0]


def component_subsets(components: Sequence[str]) -> list[set[str]]:
    return [
        {name for i, name in enumerate(components) if mask & (1 << i)}
        for mask in range(1 << len(components))
    ]


def needs_names(needs: object) -> list[str]:
    if needs is None:
        return []
    if isinstance(needs, str):
        return [needs]
    return list(needs)


def first_violation(
    outputs: dict, flag: str, dep_flag: str, subsets: list[set[str]]
) -> tuple[list[str], dict[str, bool]] | None:
    case = Case("needs invariant", (), is_pr=True)
    for subset in subsets:
        for classes in CLASS_STATES:
            if evaluate(outputs[flag], subset, classes, case) and not evaluate(
                outputs[dep_flag], subset, classes, case
            ):
                return sorted(subset), classes
    return None


def check_filtered_needs(wf: dict, all_filters: dict[str, list[str]]) -> None:
    """Invariant 2: a filtered job may not outrun a filtered dependency.

    GitHub skips a job when any `needs` job was skipped, even when the job's
    own flag is true. So every run_X job must imply the run_Y of each filtered
    dependency, for every component subset and class state. Unknown if forms
    are refused, not silently ignored.
    """
    jobs = wf["jobs"]
    outputs = jobs["changes"]["outputs"]
    subsets = component_subsets(sorted(set(all_filters) - set(CLASS_FILTERS)))
    for name, job in jobs.items():
        if_expr = normalize_if(job.get("if") or "")
        if not if_expr:
            continue
        if name in IF_EXCEPTIONS:
            assert if_expr == IF_EXCEPTIONS[name], (
                f"{name}: pinned if drifted: {if_expr!r} != {IF_EXCEPTIONS[name]!r}"
            )
            continue
        flag = flag_from_if(name, if_expr)
        for dep in needs_names(job.get("needs")):
            dep_if = normalize_if(jobs.get(dep, {}).get("if") or "")
            if not dep_if:
                continue
            dep_flag = flag_from_if(dep, dep_if)
            witness = first_violation(outputs, flag, dep_flag, subsets)
            assert witness is None, (
                f"{name}({flag}) runs while dependency {dep}({dep_flag}) is skipped: "
                f"components={witness[0]}, classes={witness[1]}"
            )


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


def check_wiring(wf: dict) -> None:
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING:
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
            assert evaluate(
                outputs[flag],
                ALL_COMPONENTS,
                {"tests_only": False, "docs_only": False},
                non_pr,
            ), f"{flag}: non-PR events must force a full run"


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
    check_contract(wf)
    check_census(all_filters)
    check_filtered_needs(wf, all_filters)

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
                "docs/ui-screenshots/images/home--home--desktop--ru-RU.png",
                "docs/ui-screenshots/README.md",
            ),
            plain_class,
            expect_components={"store_shots"},
            expect_flags={
                "run_cdn_download": True,
                "run_python_tests": True,
                "run_lint": False,
            },
        ),
        Case("root README", ("README.md",), plain_class),
        Case("ci change", (".github/workflows/ci.yml",), plain_class),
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
