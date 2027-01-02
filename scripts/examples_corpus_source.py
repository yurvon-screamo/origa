"""Matching popular words against parsed Tanaka sentences.

Two passes: the B-line headword index (exact forms) and a
boundary-checked substring pass for compound words the index misses.
The Tanaka file itself lives in tanaka_examples; select_for_words
picks up to MAX_PER_WORD shortest sentences per word.
"""

from __future__ import annotations

from collections import defaultdict
from pathlib import Path

from _bline_tokens import (
    KANA_RE,
    KANJI_RE,
    bline_forms,
    bline_ruby,
    bline_token_spans,
    spans_align,
)
from examples_inputs import load_furigana
from tanaka_examples import _iter_examples
from _cdn_corpus import corpus_dir

EXAMPLES_URL = "https://www.edrdg.org/pub/Nihongo/examples.utf.gz"
CDN = corpus_dir()

MAX_PER_WORD = 3


def is_kana(s: str) -> bool:
    return bool(KANA_RE.search(s)) and not KANJI_RE.search(s)


def _aligned_offset(ja: str, w: str, spans: list[tuple[int, int]]) -> list[int] | None:
    """First occurrence of w whose endpoints both land on token boundaries."""
    start = 0
    while (idx := ja.find(w, start)) != -1:
        if spans_align(idx, idx + len(w), spans):
            return [idx, idx + len(w)]
        start = idx + 1
    return None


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


def _register_substrings(
    sid: int,
    ja: str,
    hit_words: set[str],
    spans: list[tuple[int, int]],
    holes: set[str],
    matches: dict[str, dict[int, list[int]]],
) -> None:
    """Register boundary-confirmed substrings for words still missing a match."""
    chars = set(ja)
    by_first: dict[str, list[str]] = defaultdict(list)
    for w in holes:
        if w not in hit_words and w[0] in chars:
            by_first[w[0]].append(w)
    for ws in by_first.values():
        for w in ws:
            off = _aligned_offset(ja, w, spans)
            if off is not None:
                matches[w][sid] = off
                hit_words.add(w)


def _match_sentence(
    sid: int,
    ja: str,
    forms: set[str],
    spans: list[tuple[int, int]],
    form_to_word: dict[str, set[str]],
    matches: dict[str, dict[int, list[int]]],
    holes: set[str],
) -> set[str]:
    """Register matches for one sentence; returns words with usable offsets."""
    hit_words: set[str] = set()
    found: set[str] = set()

    # exact-form matches (index)
    for form in forms:
        for w in form_to_word.get(form, ()):
            hit_words.add(w)

    _register_substrings(sid, ja, hit_words, spans, holes, matches)

    # offsets for index hits
    for w in hit_words:
        if sid in matches[w]:
            found.add(w)
            continue
        # A reading (or an inflected form) can hit a word whose surface
        # occurs inside a different token; a later occurrence may still be
        # aligned, so only an offset-less hit earns [-1, -1].
        off = _aligned_offset(ja, w, spans)
        if off is not None:
            matches[w][sid] = off
            found.add(w)
        else:
            matches[w][sid] = [-1, -1]  # kana variant or misaligned hit
    return found


def parse_and_match(
    words: dict[str, str], examples_path: Path
) -> tuple[list[dict], dict[str, dict[int, list[int]]]]:
    """Parse examples.utf; return (sentences, matches).

    File layout: an A-line (sentence + English) is followed by its B-line
    (tokenised headword index). Matching therefore happens when the B-line
    of the *previous* A-line arrives.

    sentences: list of {"id": int, "x": str, "en": str, "f": [[surface, reading]..]}
    matches:   {word: {sid: [start, end]}} — sentence ids with word offsets.
    """
    fwd, rev = load_furigana()
    form_to_word = _build_form_to_word(words, fwd, rev)

    sentences: list[dict] = []
    matches: dict[str, dict[int, list[int]]] = defaultdict(dict)
    holes: set[str] = set(words)  # words without a match yet

    for sid, sentence, b_line in _iter_examples(examples_path):
        sentences.append(sentence)
        if b_line is None:
            continue
        ja = sentence["x"]
        sentence["f"] = bline_ruby(b_line)
        spans = bline_token_spans(ja, b_line)
        # An offset-less hit is not an example: keep the word in `holes` so a
        # later sentence can supply an aligned occurrence.
        holes -= _match_sentence(
            sid, ja, bline_forms(b_line), spans, form_to_word, matches, holes
        )

    return sentences, matches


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
