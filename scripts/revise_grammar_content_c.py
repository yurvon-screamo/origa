"""Part of revise_grammar_content.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _revise_grammar_content_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _ROMAJI_PAREN,  # noqa: F401
    _ANY_PAREN,  # noqa: F401
    _NON_JP,  # noqa: F401
    _jp_core,  # noqa: F401
    match_score,  # noqa: F401
    _quality_flag,  # noqa: F401
)


def best_reference(pattern: str, refs: list[dict]) -> tuple[dict | None, float]:
    best, best_score = None, 0.0
    for ref in refs:
        score = match_score(pattern, ref["title"])
        if score > best_score:
            best, best_score = ref, score
    return best, best_score
