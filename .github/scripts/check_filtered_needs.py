"""Invariant 2 guard for the path-filtered CI job graph.

A filtered job may not outrun a filtered dependency: GitHub skips a job
when any `needs` job was skipped, even when the job's own flag is true.
`check_lightweight_delta.py` stays the entry point; this module owns the
graph walk and the exception table.

`evaluate` is injected by the caller so the expression model lives in one
place and this module stays independently checkable.
"""

from __future__ import annotations

import re
from types import SimpleNamespace
from typing import Callable, Sequence

JOB_IF_FLAG = re.compile(r"needs\.changes\.outputs\.(run_[a-z0-9_]+)\s*==\s*'true'")
# Jobs whose `if` is not a single run_* flag are pinned as (job, expression)
# pairs. Keys must stay inside the job set, and a pinned expression must not
# parse as a single flag — otherwise the entry silently exempts a job.
IF_EXCEPTIONS = {
    "check": "always()",
    "e2e-report": "!cancelled() && needs.e2e.result != 'skipped'",
}
CLASS_STATES = (
    {"tests_only": False, "docs_only": False},
    {"tests_only": True, "docs_only": False},
    {"tests_only": False, "docs_only": True},
)


def normalize_if(expr: str) -> str:
    text = " ".join(str(expr).split())
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()
    return text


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
    outputs: dict,
    flag: str,
    dep_flag: str,
    subsets: list[set[str]],
    evaluate: Callable[[str, set[str], dict[str, bool], object], bool],
) -> tuple[list[str], dict[str, bool]] | None:
    case = SimpleNamespace(is_pr=True)
    for subset in subsets:
        for classes in CLASS_STATES:
            if evaluate(outputs[flag], subset, classes, case) and not evaluate(
                outputs[dep_flag], subset, classes, case
            ):
                return sorted(subset), classes
    return None


def check_filtered_needs(
    wf: dict,
    all_filters: dict[str, list[str]],
    class_filters: Sequence[str],
    evaluate: Callable[[str, set[str], dict[str, bool], object], bool],
) -> None:
    """Every run_X job must imply the run_Y of each filtered dependency."""
    jobs = wf["jobs"]
    outputs = jobs["changes"]["outputs"]
    assert set(IF_EXCEPTIONS) <= set(jobs), (
        f"stale exception job: {sorted(set(IF_EXCEPTIONS) - set(jobs))}"
    )
    for name, pinned in IF_EXCEPTIONS.items():
        assert not JOB_IF_FLAG.findall(pinned), (
            f"{name}: pinned if must not be a run_* flag: {pinned!r}"
        )
    components = sorted(set(all_filters) - set(class_filters))
    subsets = component_subsets(components)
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
            dep_job = jobs.get(dep)
            if dep_job is None:
                continue
            dep_if = normalize_if(dep_job.get("if") or "")
            if not dep_if:
                continue
            dep_flag = flag_from_if(dep, dep_if)
            witness = first_violation(outputs, flag, dep_flag, subsets, evaluate)
            assert witness is None, (
                f"{name}({flag}) runs while dependency {dep}({dep_flag}) is skipped: "
                f"components={witness[0]}, classes={witness[1]}"
            )
