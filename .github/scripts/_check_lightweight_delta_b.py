"""Part of check_lightweight_delta.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import ast
import re
from check_filtered_needs import IF_EXCEPTIONS, check_filtered_needs, flag_from_if  # noqa: E402
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_lightweight_delta_b_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    matches_pattern,
    imported_names,
)



def predicate_quantifier(wf: dict) -> str:
    """The components step's quantifier; absent or empty is the action default."""
    steps = wf["jobs"]["changes"]["steps"]
    detectors = [s for s in steps if s.get("id") == "components"]
    assert len(detectors) == 1, "expected one component detector in changes"
    value = str(detectors[0].get("with", {}).get("predicate-quantifier") or "")
    return value or "some"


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
