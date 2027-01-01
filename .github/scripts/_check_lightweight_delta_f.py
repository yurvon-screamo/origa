"""Part of check_lightweight_delta.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path, PurePosixPath
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_lightweight_delta_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    matches_pattern,
    predicate_quantifier,
    imported_names,
    job_flag,
)
from _check_lightweight_delta_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    REPO_ROOT,
    CLASS_FILTERS,
    STEP_SCRIPT,
    matches_any,
    tracked_files,
    sibling_modules,
    python_closure,
    check_step_inputs,
)
from _check_lightweight_delta_e import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    REPO,
    BEFORE,
    AFTER,
    components_for,
    classes_for,
    fake_fetch,
    check_scenario,
)
from _check_lightweight_delta_f_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    COMPONENT_ROOTS,
    check_quantifier,
    quantifier_step,
    is_test_like,
    is_doc_like,
)



def commits_path(at: str) -> str:
    return f"/repos/{REPO}/commits?sha=master&until={at}&per_page=1"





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

def check_model() -> None:
    """Pin the final-exclusion model directly, independent of the workflow."""
    assert not matches_any("x/docs/a", ["x/**", "!x/docs/**", "x/docs/a"])
    assert not matches_any("x/docs/a", ["!x/docs/**", "x/**"])
    assert matches_any("x/b", ["!x/docs/**", "x/**"])
    assert not matches_any("elsewhere/b", ["x/**", "!x/docs/**"])

def gate_stub(conclusion: str, at: str) -> dict[str, str]:
    return {
        "name": "CI Gate",
        "status": "completed",
        "conclusion": conclusion,
        "completed_at": at,
        "details_url": f"https://github.com/{REPO}/actions/runs/100/job/1",
    }
