"""Part of check_generation.py, extracted without behavior change (uwuwu#3493)."""

import re
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_generation_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    ngrams_jp,  # noqa: F401
    ngrams_words,  # noqa: F401
)


LOCALES = ("English", "Russian", "Korean", "Vietnamese")


def check_copy(g: dict, ctx: dict) -> list[str]:
    refs = ctx.get("reference", {})
    jp_ref, text_ref = set(), set()
    for fact in refs.get("jnihongo") or []:
        jp_ref |= ngrams_jp(fact.get("summary_ja", ""))
        for u in fact.get("usages", []):
            jp_ref |= ngrams_jp(u.get("desc_ja", ""))
            for e in u.get("examples", []):
                jp_ref |= ngrams_jp(e.get("jp", ""))
                text_ref |= ngrams_words(e.get("en", ""))
        text_ref |= ngrams_words(fact.get("summary_en", ""))
    han = refs.get("hanabira") or {}
    for e in han.get("examples", []):
        jp_ref |= ngrams_jp(e.get("jp", ""))
        text_ref |= ngrams_words(e.get("en", ""))

    # The pattern formula itself (＋keywords) is grammar, not copying: a
    # valid example MUST contain it, and formulas longer than the n-gram
    # size guarantee overlap. Drop reference grams that carry a keyword.
    keywords = [k for grp in ctx.get("detection", {}).get("keywords", []) for k in grp]
    pattern_core = re.sub(r"[～〜\s]", "", ctx["rule"].get("pattern") or "")
    stop = [k for k in keywords if k] + ([pattern_core] if pattern_core else [])
    if stop:
        jp_ref = {
            gram for gram in jp_ref if not any(s in gram or gram in s for s in stop)
        }

    errs = []
    for ex in g.get("jp_examples", []):
        grams = ngrams_jp(ex)
        if grams and jp_ref and len(grams & jp_ref) / len(grams) > 0.30:
            errs.append(f"jp example overlaps reference ≥30%: {ex[:40]}…")
    for loc in LOCALES:
        expl = (g.get(loc) or {}).get("explanation", "")
        grams = ngrams_words(expl)
        if grams and text_ref and len(grams & text_ref) / len(grams) > 0.25:
            errs.append(f"{loc}.explanation overlaps reference ≥25%")
    return errs
