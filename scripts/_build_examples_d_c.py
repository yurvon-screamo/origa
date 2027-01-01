"""Part of _build_examples_d.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from collections import defaultdict
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _build_examples_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    is_kana,  # noqa: F401
    OldCorpusError,  # noqa: F401
    read_old_corpus_index,  # noqa: F401
    parse_old_chunk_row,  # noqa: F401
)
from _build_examples_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CDN,  # noqa: F401
    _aligned_offset,  # noqa: F401
    load_popular_words,  # noqa: F401
    read_old_corpus_chunk_maps,  # noqa: F401
)


def load_furigana() -> tuple[dict[str, set[str]], dict[str, set[str]]]:
    """JmdictFurigana: (form->readings, reading->forms)."""
    fwd: dict[str, set[str]] = defaultdict(set)
    rev: dict[str, set[str]] = defaultdict(set)
    f = CDN / "dictionaries" / "JmdictFurigana.txt"
    with f.open(encoding="utf-8-sig") as fh:
        for line in fh:
            p = line.rstrip("\n").split("|")
            if len(p) >= 2 and p[0] and p[1]:
                fwd[p[0]].add(p[1])
                rev[p[1]].add(p[0])
    return fwd, rev


def _build_form_to_word(
    words: dict[str, str],
    fwd: dict[str, set[str]],
    rev: dict[str, set[str]],
) -> dict[str, set[str]]:
    """Map every index form (surface or reading) to its candidate words."""
    form_to_word: dict[str, set[str]] = defaultdict(set)
    for w in words:
        form_to_word[w].add(w)
        for reading in fwd.get(w, ()):  # kanji word -> readings
            form_to_word[reading].add(w)
        if is_kana(w):
            for form in rev.get(w, ()):  # kana word -> kanji forms
                form_to_word[form].add(w)
    return form_to_word
