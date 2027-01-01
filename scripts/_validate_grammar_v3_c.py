"""Part of validate_grammar_v3.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _validate_grammar_v3_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    NUANCE_TAGS,  # noqa: F401
    Report,  # noqa: F401
    validate_nuances,  # noqa: F401
)
from _validate_grammar_v3_c_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    RELATIONS,  # noqa: F401
    validate_related_patterns,  # noqa: F401
    entry_self_reference,  # noqa: F401
)


def validate_warnings(warnings: object, loc: str, report: Report) -> None:
    if warnings is None:
        return
    if not isinstance(warnings, list) or any(
        not isinstance(w, str) or not w.strip() for w in warnings
    ):
        report.error(loc, "warnings must be a list of non-empty strings")
