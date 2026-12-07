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
from pathlib import Path, PurePosixPath
from typing import Sequence

import yaml

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"
GATE_COMPLETENESS = REPO_ROOT / ".github" / "scripts" / "check_gate_completeness.py"

CLASS_FILTERS = ("changed", "tests", "docs_md")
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
DOCS_EXTRA_FLAGS = ("run_cdn_download", "run_test", "run_wasm_test")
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


def job_for(flag: str) -> str:
    return JOB_OVERRIDES.get(flag, flag.removeprefix("run_").replace("_", "-"))


COMPONENT = re.compile(r"steps\.components\.outputs\.([a-z0-9_]+) == 'true'")
CLASS_GUARD = re.compile(r"steps\.delta_class\.outputs\.([a-z_]+) != 'true'")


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


def eval_bool(expression: str) -> bool:
    tree = ast.parse(expression, mode="eval")

    def visit(node: ast.AST) -> bool:
        if isinstance(node, ast.Expression):
            return visit(node.body)
        if isinstance(node, ast.Constant):
            return bool(node.value)
        if isinstance(node, ast.BoolOp):
            values = [visit(value) for value in node.values]
            return all(values) if isinstance(node.op, ast.And) else any(values)
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.Not):
            return not visit(node.operand)
        raise AssertionError(f"unsupported expression node: {node!r}")

    return visit(tree)


def evaluate(
    expr: str, components: set[str], classes: dict[str, bool], is_pr: bool
) -> bool:
    text = str(expr).strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    text = re.sub(
        r"github\.event_name != 'pull_request'",
        "False" if is_pr else "True",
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
    gate = "\n".join(str(s.get("run") or "") for s in wf["jobs"]["check"]["steps"])
    assert '== "skipped" && "$run" == "false"' in gate, (
        "the gate must accept skipped only with run=false"
    )
    assert "always()" in str(wf["jobs"]["check"].get("if")), "gate lost if: always()"


def check_scenario(
    wf: dict,
    all_filters: dict[str, list[str]],
    name: str,
    files: Sequence[str],
    expected_classes: dict[str, bool],
) -> None:
    components = components_for(files, all_filters)
    classes = classes_for(files, all_filters)
    assert classes == expected_classes, f"{name}: class mismatch: {classes}"
    denominator = sum(matches_any(path, all_filters["changed"]) for path in files)
    assert denominator == len(files), f"{name}: denominator filter misses a file"
    outputs = wf["jobs"]["changes"]["outputs"]
    if classes["tests_only"]:
        skipped = set(HEAVY_FLAGS)
    elif classes["docs_only"]:
        skipped = set(HEAVY_FLAGS + DOCS_EXTRA_FLAGS)
    else:
        skipped = set()
    for flag in HEAVY_FLAGS + DOCS_EXTRA_FLAGS + KEEP_RUNNING:
        base = evaluate(
            outputs[flag],
            components,
            {"tests_only": False, "docs_only": False},
            is_pr=True,
        )
        actual = evaluate(outputs[flag], components, classes, is_pr=True)
        expected = False if flag in skipped else base
        assert actual is expected, f"{name}: {flag} = {actual}, expected {expected}"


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
    for flag in outputs:
        if flag.startswith("run_"):
            assert evaluate(
                outputs[flag],
                ALL_COMPONENTS,
                {"tests_only": False, "docs_only": False},
                is_pr=False,
            ), f"{flag}: non-PR events must force a full run"


def main() -> None:
    wf = workflow()
    all_filters = filters()
    assert set(CLASS_FILTERS).issubset(all_filters), "class filters disappeared"
    check_contract(wf)
    check_census(all_filters)

    rust_test = "origa/src/domain/knowledge/lesson_builder/tests.rs"
    prod_file = "origa/src/domain/knowledge/lesson_builder/mod.rs"
    test_class = {"tests_only": True, "docs_only": False}
    docs_class = {"tests_only": False, "docs_only": True}
    plain_class = {"tests_only": False, "docs_only": False}
    scenarios = (
        ("rust tests", [rust_test], test_class),
        ("wasm tests", ["origa_ui/src/loaders/example_loader_tests.rs"], test_class),
        ("e2e unit tests", ["end2end/shots/capture.test.ts"], test_class),
        ("mixed diff", [rust_test, prod_file], plain_class),
        ("e2e docs", ["end2end/AGENTS.md", "end2end/README.md"], docs_class),
        ("core docs", ["origa/docs/glossary.md"], docs_class),
        ("wasm docs", ["origa_ui/AGENTS.md"], docs_class),
        ("screenshot spec", ["end2end/screenshots-spec/capture.spec.ts"], plain_class),
        ("root README", ["README.md"], plain_class),
        ("ci change", [".github/workflows/ci.yml"], plain_class),
        ("empty diff", [], plain_class),
    )
    for name, files, expected in scenarios:
        check_scenario(wf, all_filters, name, files, expected)

    check_wiring(wf)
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
