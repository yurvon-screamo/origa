"""Part of revise_grammar_content.py, extracted without behavior change (uwuwu#3493)."""

import re
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _revise_grammar_content_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CONTENT_FIELDS,  # noqa: F401
    LOCALES,  # noqa: F401
    MIN_EXAMPLES,  # noqa: F401
    validate_revision,  # noqa: F401
)
from _revise_grammar_content_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CORPUS,  # noqa: F401
    _bigrams,  # noqa: F401
    load_references,  # noqa: F401
    _example_jp_count,  # noqa: F401
    cmd_apply,  # noqa: F401
)

_ROMAJI_PAREN = re.compile(r"\([^)]*\)")

_ANY_PAREN = re.compile(r"[（(][^）)]*[）)]")

_NON_JP = re.compile(r"[^ぁ-ヿ㐀-䶿一-鿿]+")


def _jp_core(title: str) -> str:
    """Japanese-only core of a title: romaji parens, glosses, waves, spaces out."""
    s = _ROMAJI_PAREN.sub("", title)
    s = _ANY_PAREN.sub("", s)
    s = _NON_JP.sub("", s)
    return s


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


def _quality_flag(our: dict) -> str:
    """Cheap priority heuristics: which rules need attention first."""
    flags = []
    for loc in LOCALES:
        c = our[loc]
        if len(c["explanation"].strip()) < 150:
            flags.append(f"thin-explanation/{loc[:2].lower()}")
        if _example_jp_count(c["examples"]) < MIN_EXAMPLES:
            flags.append(f"few-examples/{loc[:2].lower()}")
        jp = [line for line in c["examples"].split("\n") if re.search(r"[ぁ-ヿ]", line)]
        tr = [
            line
            for line in c["examples"].split("\n")
            if re.search(r"[а-яА-Яa-z]", line)
        ]
        if jp and len(jp) > len(tr):
            flags.append(f"untranslated-examples/{loc[:2].lower()}")
    return ",".join(sorted(set(flags)))
