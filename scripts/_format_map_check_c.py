"""Part of _format_map_check.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re

_RUN_RE = re.compile(r"[\u3041-\u309F\u30A0-\u30FF\u3400-\u4DBF\u4E00-\u9FFF]+")

_OPTIONALITY_RE = re.compile(r"（[^）]*）|\[[^\]]*\]")


def pattern_substrings(pattern: str) -> set[str]:
    """All ≥2-char substrings of the pattern's kana/kanji runs.

    Optionality markers （…）/[…] and the ～/＿ placeholders are stripped
    first (～（よ）う legitimately yields no ≥2-char substrings — the
    chain-skip rule handles that).
    """
    text = _OPTIONALITY_RE.sub("", pattern).replace("～", "").replace("＿", "")
    out: set[str] = set()
    # The ／ and / splits are defensive (neither occurs inside a kana/kanji
    # run); the live separator is ・ (U+30FB, inside the katakana range).
    for run in _RUN_RE.findall(text):
        for alt in re.split(r"[／/・]", run):
            for i in range(len(alt)):
                for j in range(i + 2, len(alt) + 1):
                    out.add(alt[i:j])
    return out
