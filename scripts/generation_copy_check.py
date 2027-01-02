"""Copy check of a generated rule against its reference texts.

N-gram overlap of the generated Japanese examples and explanations
against the J-nihongo and Hanabira references in the rule's context:
10-char grams for Japanese, 5-word grams for other locales. The
pattern formula itself (plus detection keywords) is grammar, not
copying — a valid example must contain it — so reference grams that
carry a keyword or the pattern core are dropped before comparing.
"""

from __future__ import annotations

import re

LOCALES = ("English", "Russian", "Korean", "Vietnamese")
JP_OVERLAP_LIMIT = 0.30
TEXT_OVERLAP_LIMIT = 0.25


def ngrams_jp(s: str, n: int = 10) -> set[str]:
    s = re.sub(r"\s+", "", s)
    return {s[i : i + n] for i in range(len(s) - n + 1)}


def ngrams_words(s: str, n: int = 5) -> set[str]:
    ws = re.findall(r"[\w]+", s.lower())
    return {" ".join(ws[i : i + n]) for i in range(len(ws) - n + 1)}


def reference_grams(ctx: dict) -> tuple[set[str], set[str]]:
    """(japanese, other-locale) n-grams of every reference text in ctx."""
    jp_ref: set[str] = set()
    text_ref: set[str] = set()
    refs = ctx.get("reference", {})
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
    return jp_ref, text_ref


def drop_keyword_grams(jp_ref: set[str], ctx: dict) -> set[str]:
    """Reference grams carrying a detection keyword or the pattern core."""
    keywords = [k for grp in ctx.get("detection", {}).get("keywords", []) for k in grp]
    pattern_core = re.sub(r"[～〜\s]", "", ctx["rule"].get("pattern") or "")
    stop = [k for k in keywords if k] + ([pattern_core] if pattern_core else [])
    if not stop:
        return jp_ref
    return {gram for gram in jp_ref if not any(s in gram or gram in s for s in stop)}


def _overlaps(grams: set[str], reference: set[str], limit: float) -> bool:
    return bool(grams and reference and len(grams & reference) / len(grams) > limit)


def check_copy(g: dict, ctx: dict) -> list[str]:
    jp_ref, text_ref = reference_grams(ctx)
    jp_ref = drop_keyword_grams(jp_ref, ctx)

    errs = []
    for ex in g.get("jp_examples", []):
        if _overlaps(ngrams_jp(ex), jp_ref, JP_OVERLAP_LIMIT):
            errs.append(f"jp example overlaps reference ≥30%: {ex[:40]}…")
    for loc in LOCALES:
        expl = (g.get(loc) or {}).get("explanation", "")
        if _overlaps(ngrams_words(expl), text_ref, TEXT_OVERLAP_LIMIT):
            errs.append(f"{loc}.explanation overlaps reference ≥25%")
    return errs
