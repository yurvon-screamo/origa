"""Part of check_generation.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_generation_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOCALES,  # noqa: F401
    ngrams_jp,  # noqa: F401
    ngrams_words,  # noqa: F401
    check_copy,  # noqa: F401
)

MIN_FIELD_LEN = {
    # RU/EN vs compact asian locales (Korean/Vietnamese run shorter)
    "short_description": 10,
    "explanation": 250,
    "how_to_form": 40,
    "examples": 120,
    "pro_tip": 15,
}

MIN_FIELD_LEN_KO_VI = {
    "short_description": 8,
    "explanation": 200,
    "how_to_form": 30,
    "examples": 90,
    "pro_tip": 10,
}


def check_schema(g: dict) -> list[str]:
    errs = []
    for loc in LOCALES:
        block = g.get(loc)
        if not isinstance(block, dict):
            errs.append(f"{loc}: missing block")
            continue
        limits = MIN_FIELD_LEN if loc in ("English", "Russian") else MIN_FIELD_LEN_KO_VI
        for f, minlen in limits.items():
            v = block.get(f)
            if not isinstance(v, str) or len(v.strip()) < minlen:
                errs.append(f"{loc}.{f}: missing/too thin")
        nu = block.get("nuances")
        if not isinstance(nu, dict) or not (
            isinstance(nu.get("common_mistakes"), list)
            and isinstance(nu.get("notes"), list)
            and (nu.get("common_mistakes") or nu.get("notes"))
        ):
            errs.append(f"{loc}.nuances: malformed/empty")
    jp = g.get("jp_examples")
    if not isinstance(jp, list) or len(jp) < 3:
        errs.append(
            f"jp_examples: {len(jp) if isinstance(jp, list) else 'missing'} < 3"
        )
    return errs
