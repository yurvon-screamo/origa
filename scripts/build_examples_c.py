"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from _bline_tokens import (
    KANA_RE,
    KANJI_RE,
    bline_forms,
    bline_ruby,
    bline_token_spans,
    spans_align,
)

MAX_PER_WORD = 3

def select_for_words(
    sentences: list[dict],
    matches: dict[str, dict[int, list[int]]],
    words: dict[str, str],
) -> dict[str, list[dict]]:
    """Pick up to MAX_PER_WORD sentences per word: shortest first (textbook register).

    Kanji words take only sentences where the word SURFACES (`start >= 0`):
    offset-less kana-variant matches (`[-1,-1]`, e.g. the auxiliary てしまう
    usage of 仕舞う) do not demonstrate the card word at all — an example
    without the word is worse than no example.
    """
    sel: dict[str, list[dict]] = {}
    for w in sorted(words):
        cand = matches.get(w, {})
        if KANJI_RE.search(w):
            cand = {sid: off for sid, off in cand.items() if off[0] >= 0}
        if not cand:
            continue
        ranked = sorted(
            cand.items(),
            key=lambda kv: (kv[1][0] == -1, len(sentences[kv[0]]["x"]), kv[0]),
        )[:MAX_PER_WORD]
        sel[w] = [{"sid": s, "start": off[0], "end": off[1]} for s, off in ranked]
    return sel
