"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from collections import defaultdict
from pathlib import Path
from _bline_tokens import (
    bline_forms,
    bline_ruby,
    bline_token_spans,
)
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
from _build_examples_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MAX_SENT_CHARS,  # noqa: F401
    MIN_SENT_CHARS,  # noqa: F401
    SENT_END,  # noqa: F401
    RE_GENDER_TAG,  # noqa: F401
    RE_ID_TAG,  # noqa: F401
    RE_TRAIL_WS,  # noqa: F401
    clean_en,  # noqa: F401
    _iter_examples,  # noqa: F401
    read_old_corpus,  # noqa: F401
)
from _build_examples_d_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    load_furigana,  # noqa: F401
    _build_form_to_word,  # noqa: F401
)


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

    def register_substrings(
        sid: int, ja: str, hit_words: set[str], spans: list[tuple[int, int]]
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

    def match_sentence(
        sid: int, ja: str, forms: set[str], spans: list[tuple[int, int]]
    ) -> set[str]:
        """Register matches for one sentence; returns words with usable offsets."""
        hit_words: set[str] = set()
        found: set[str] = set()

        # exact-form matches (index)
        for form in forms:
            for w in form_to_word.get(form, ()):
                hit_words.add(w)

        register_substrings(sid, ja, hit_words, spans)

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

    for sid, sentence, b_line in _iter_examples(examples_path):
        sentences.append(sentence)
        if b_line is None:
            continue
        ja = sentence["x"]
        sentence["f"] = bline_ruby(b_line)
        spans = bline_token_spans(ja, b_line)
        # An offset-less hit is not an example: keep the word in `holes` so a
        # later sentence can supply an aligned occurrence.
        holes -= match_sentence(sid, ja, bline_forms(b_line), spans)

    return sentences, matches
