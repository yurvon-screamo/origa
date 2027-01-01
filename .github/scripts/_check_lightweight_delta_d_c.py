"""Part of _check_lightweight_delta_d.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from typing import Sequence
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


def sibling_modules(folder: str, name: str, tracked: set[str]) -> list[str]:
    """Tracked files an absolute import resolves to next to the importer."""
    stem = f"{folder}/{name.replace('.', '/')}"
    found = []
    for candidate in (f"{stem}.py", f"{stem}/__init__.py"):
        if candidate in tracked:
            found.append(candidate)
    return found
