"""Part of _check_lightweight_delta_f.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import PurePosixPath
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

COMPONENT_ROOTS = {"origa", "origa_ui", "end2end"}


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
