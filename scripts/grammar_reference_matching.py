"""Matching our grammar patterns against Hanabira reference titles.

The comparison core is the Japanese-only core of a title (romaji
parentheses, glosses and non-Japanese text stripped): exact core
match, containment for non-trivial cores, otherwise bigram overlap.
Pure text functions; loading the references is the worklist's job.
"""

from __future__ import annotations

import re

_ROMAJI_PAREN = re.compile(r"\([^)]*\)")
_ANY_PAREN = re.compile(r"[（(][^）)]*[）)]")
_NON_JP = re.compile(r"[^ぁ-ヿ㐀-䶿一-鿿]+")


def _jp_core(title: str) -> str:
    """Japanese-only core of a title: romaji parens, glosses, waves, spaces out."""
    s = _ROMAJI_PAREN.sub("", title)
    s = _ANY_PAREN.sub("", s)
    s = _NON_JP.sub("", s)
    return s


def _bigrams(s: str) -> set[str]:
    return {s[i : i + 2] for i in range(len(s) - 1)} if len(s) > 1 else {s}


def match_score(our_pattern: str, ref_title: str) -> float:
    """0..1 similarity between our pattern and a reference title."""
    a, b = _jp_core(our_pattern), _jp_core(ref_title)
    if not a or not b:
        return 0.0
    if a == b:
        return 1.0
    short, long_ = (a, b) if len(a) <= len(b) else (b, a)
    # Substring containment only counts for non-trivial cores: a single
    # kana (と, に) nests into thousands of unrelated titles.
    if len(short) >= 4 and short in long_:
        return 0.9
    ja, jb = _bigrams(a), _bigrams(b)
    return len(ja & jb) / len(ja | jb) if ja | jb else 0.0


def best_reference(pattern: str, refs: list[dict]) -> tuple[dict | None, float]:
    best, best_score = None, 0.0
    for ref in refs:
        score = match_score(pattern, ref["title"])
        if score > best_score:
            best, best_score = ref, score
    return best, best_score
