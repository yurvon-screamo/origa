"""Choosing the popular words that demonstrate a kanji's readings.

One kanji entry at a time: drop popular words that are broken (no
Russian translation in the chunks) or outside every JLPT list, then
make sure each surviving reading is demonstrated by a kept word,
adding the closest-JLPT candidate that covers it. Readings no JLPT
word covers are reported back so the caller can drop them.

Pure functions over plain data (chunk entries, JLPT lists, the furigana
lookup); the coverage test itself lives in kanji_reading_coverage.
"""

from __future__ import annotations

from furigana_spans import kata_to_hira
from kanji_reading_coverage import word_covers_reading

JLPT_ORDER = ["N5", "N4", "N3", "N2", "N1"]

# (reading, "on" | "kun") pairs of one kanji entry, in entry order.
ReadingKind = tuple[str, str]
# (word, distance between the word's JLPT level and the kanji's own).
Candidate = tuple[str, int]


def jlpt_priority(level: str) -> int:
    return JLPT_ORDER.index(level) if level in JLPT_ORDER else 99


def _has_russian(word: str, chunks: dict[str, dict]) -> bool:
    return bool(chunks.get(word, {}).get("russian_translation", "").strip())


def valid_popular_words(
    words: list[str], chunks: dict[str, dict], jlpt_word_set: set[str]
) -> tuple[list[str], list[str]]:
    """Kept words and removed words, order preserved.

    A word stays when it exists in the chunks with a Russian
    translation and appears in a JLPT list.
    """
    kept: list[str] = []
    removed: list[str] = []
    for w in words:
        if w in chunks and _has_russian(w, chunks) and w in jlpt_word_set:
            kept.append(w)
        else:
            removed.append(w)
    return kept, removed


def reading_hira(reading: str, rtype: str) -> str:
    """The reading in the hiragana form the coverage test compares."""
    return kata_to_hira(reading) if rtype == "on" else reading


def covered_reading_indexes(
    readings: list[ReadingKind],
    kanji: str,
    popular: list[str],
    furigana_lookup: dict[str, list[tuple[str, str]]],
) -> set[int]:
    """Indexes of readings already demonstrated by a kept popular word."""
    covered: set[int] = set()
    for i, (reading, rtype) in enumerate(readings):
        if any(
            word_covers_reading(
                w, kanji, reading_hira(reading, rtype), rtype, furigana_lookup
            )
            for w in popular
        ):
            covered.add(i)
    return covered


def candidate_pool(
    kanji: str,
    jlpt: str,
    chunks: dict[str, dict],
    jlpt_lists: dict[str, list[str]],
    popular: list[str],
) -> list[Candidate]:
    """JLPT-only words containing the kanji, closest level first in effect.

    A word is a candidate when it has a Russian translation and is not
    already kept; its priority is the JLPT distance to the kanji's level.
    Duplicates across levels keep the first (closest-level) priority.
    """
    candidates: list[Candidate] = []
    seen: set[str] = set()
    for lvl in JLPT_ORDER:
        for w in jlpt_lists.get(lvl, []):
            if w in chunks and kanji in w and _has_russian(w, chunks):
                if w not in popular and w not in seen:
                    seen.add(w)
                    candidates.append(
                        (w, abs(jlpt_priority(jlpt) - jlpt_priority(lvl)))
                    )
    return candidates


def pick_covering_words(
    readings: list[ReadingKind],
    uncovered: list[int],
    kanji: str,
    candidates: list[Candidate],
    popular: list[str],
    furigana_lookup: dict[str, list[tuple[str, str]]],
) -> tuple[list[str], set[int]]:
    """For each uncovered reading, add its best covering candidate.

    Mutates `popular` and returns the added words in pick order with
    the reading indexes they now cover. A reading with no covering
    candidate is simply left uncovered.
    """
    added: list[str] = []
    picked: set[int] = set()
    for idx in uncovered:
        reading, rtype = readings[idx]
        r_hira = reading_hira(reading, rtype)
        best_word: str | None = None
        best_priority = 999
        for w, p in candidates:
            if w in popular:
                continue
            if word_covers_reading(w, kanji, r_hira, rtype, furigana_lookup):
                if p < best_priority:
                    best_word, best_priority = w, p
        if best_word:
            popular.append(best_word)
            added.append(best_word)
            picked.add(idx)
    return added, picked


def fill_popular_slots(
    popular: list[str], candidates: list[Candidate], needed: int
) -> list[str]:
    """Top `popular` up to `needed` words with the closest candidates."""
    added: list[str] = []
    candidates.sort(key=lambda x: (x[1], x[0]))
    for w, _p in candidates:
        if len(popular) >= needed:
            break
        if w not in popular:
            popular.append(w)
            added.append(w)
    return added


def fallback_popular_word(kanji: str, chunks: dict[str, dict]) -> str | None:
    """First chunk word containing the kanji with a Russian translation."""
    for w in chunks:
        if kanji in w and _has_russian(w, chunks):
            return w
    return None
