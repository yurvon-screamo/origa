"""Step inputs of the gated CI jobs.

A job gated by a `run_*` flag runs a repo script; the script's import
closure is the job's input. This module walks that closure from a step's
`run:` line and checks that a component enabling the flag matches every
file in it, and that the test and docs class filters agree with a
census of the tracked tree.
"""

from __future__ import annotations

import ast
import re
import subprocess
from pathlib import PurePosixPath

from check_filtered_needs import IF_EXCEPTIONS, flag_from_if
from ci_delta_model import (
    CLASS_FILTERS,
    REPO_ROOT,
    Case,
    evaluate,
    matches_any,
)

COMPONENT_ROOTS = {"origa", "origa_ui", "end2end"}
# A repo script named anywhere in a `run:`: also behind a variable prefix
# such as `$GITHUB_WORKSPACE/`, or inside a `docker run` command line. The
# path must start a token, so `translator/scripts/x.py` is not cut into a
# `scripts/` tail. Not seen: python modules started by a shell wrapper
# (`.sh`) or through `-m`.
STEP_SCRIPT = re.compile(
    r"(?<![\w./-])(?:\$[\w{}]+/)?((?:\.github|scripts)/[\w/]+\.py)"
)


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
