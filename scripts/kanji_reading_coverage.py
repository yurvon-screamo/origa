"""Does a reading live, and does a word demonstrate it?

Predicates over the indexes furigana_spans builds: an ON or KUN reading
is alive when an attested reading matches it (equality or a prefix
either way), and a word covers a reading when one of its spans assigns
that reading to the kanji in question. Shared by the kanji readings
audit and the reading-frequency scripts, which must all agree on what
"covers" means.
"""

from __future__ import annotations

from furigana_spans import kata_to_hira, parse_furigana_spans

__all__ = [
    "kata_to_hira",
    "reading_matches_kun",
    "reading_matches_on",
    "word_covers_reading",
]


def reading_matches_on(on_hira: str, alive_set: set[str]) -> bool:
    """Check if an ON reading (converted to hiragana) matches any alive reading."""
    for alive in alive_set:
        if alive == on_hira:
            return True
        if alive.startswith(on_hira) or on_hira.startswith(alive):
            return True
    return False


def reading_matches_kun(kun: str, alive_set: set[str]) -> bool:
    """Check if a KUN reading matches any alive reading."""
    prefix = kun.split(".")[0] if "." in kun else kun
    for alive in alive_set:
        if alive.startswith(prefix) or prefix.startswith(alive):
            return True
    return False


def word_covers_reading(
    word: str,
    kanji: str,
    reading_hira: str,
    reading_type: str,
    furigana_lookup: dict[str, list[tuple[str, str]]],
) -> bool:
    """Check if a word demonstrates the given reading for the kanji."""
    if kanji not in word:
        return False
    entries = furigana_lookup.get(word, [])
    if not entries:
        return False
    for _full_reading, spans_str in entries:
        for pos, span_reading in parse_furigana_spans(word, spans_str):
            if word[pos] == kanji:
                span_hira = span_reading
                if reading_type == "on":
                    if (
                        span_hira == reading_hira
                        or span_hira.startswith(reading_hira)
                        or reading_hira.startswith(span_hira)
                    ):
                        return True
                else:
                    prefix = (
                        reading_hira.split(".")[0]
                        if "." in reading_hira
                        else reading_hira
                    )
                    if span_hira.startswith(prefix) or prefix.startswith(span_hira):
                        return True
    return False
