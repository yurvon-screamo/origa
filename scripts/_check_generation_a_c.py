"""Part of _check_generation_a.py, extracted without behavior change (uwuwu#3493)."""

import re


def ngrams_jp(s: str, n: int = 10) -> set[str]:
    s = re.sub(r"\s+", "", s)
    return {s[i : i + n] for i in range(len(s) - n + 1)}


def ngrams_words(s: str, n: int = 5) -> set[str]:
    ws = re.findall(r"[\w]+", s.lower())
    return {" ".join(ws[i : i + n]) for i in range(len(ws) - n + 1)}
