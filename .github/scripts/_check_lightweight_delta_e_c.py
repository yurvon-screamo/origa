"""Part of _check_lightweight_delta_e.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from typing import Sequence
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_lightweight_delta_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    REPO_ROOT,  # noqa: F401
    CLASS_FILTERS,  # noqa: F401
    STEP_SCRIPT,  # noqa: F401
    matches_any,  # noqa: F401
    tracked_files,  # noqa: F401
    sibling_modules,  # noqa: F401
    python_closure,  # noqa: F401
    check_step_inputs,  # noqa: F401
)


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


def fake_fetch(api: dict[str, object]):
    def fetch(path: str) -> object:
        if path not in api:
            raise AssertionError(f"unexpected API call: {path}")
        return api[path]

    return fetch
