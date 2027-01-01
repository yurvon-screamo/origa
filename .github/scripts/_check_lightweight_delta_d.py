"""Part of check_lightweight_delta.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import ast
import re
import subprocess
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_lightweight_delta_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    matches_pattern,  # noqa: F401
    predicate_quantifier,  # noqa: F401
    imported_names,  # noqa: F401
    job_flag,  # noqa: F401
)
from _check_lightweight_delta_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    DOCS_EXTRA_FLAGS,  # noqa: F401
    KEEP_RUNNING,  # noqa: F401
    PR_ONLY_FLAGS,  # noqa: F401
    JOB_OVERRIDES,  # noqa: F401
    ALL_COMPONENTS,  # noqa: F401
    job_for,  # noqa: F401
    COMPONENT,  # noqa: F401
    CLASS_GUARD,  # noqa: F401
    Case,  # noqa: F401
    evaluate,  # noqa: F401
    check_wiring,  # noqa: F401
)
from _check_lightweight_delta_d_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    matches_any,  # noqa: F401
    sibling_modules,  # noqa: F401
)


REPO_ROOT = Path(__file__).resolve().parents[2]

CLASS_FILTERS = ("changed", "tests", "docs_md")

STEP_SCRIPT = re.compile(
    r"(?<![\w./-])(?:\$[\w{}]+/)?((?:\.github|scripts)/[\w/]+\.py)"
)


def tracked_files() -> list[str]:
    result = subprocess.run(
        ["git", "ls-files"], cwd=REPO_ROOT, capture_output=True, text=True, check=True
    )
    return result.stdout.splitlines()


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
