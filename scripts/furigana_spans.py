"""Reading the furigana span annotations of JmdictFurigana.

One file format: `word|reading|span;span` lines where a span locates a
kanji inside the word and gives its reading. This module turns that
into per-kanji hiragana readings (the alive index) and a word lookup.

The matching predicates over these indexes live in
kanji_reading_coverage; this module only parses.
"""

from __future__ import annotations

from collections import defaultdict
from pathlib import Path

KATAKANA_TO_HIRAGANA = str.maketrans(
    "ァアイウエオカキクケコサシスセソタチツテトナニヌネノ"
    "ハヒフヘホマミムメモヤユヨラリルレロワヲン"
    "ッャュョヮ"
    "ガギグゲゴザジズゼゾダヂヅデドバビブベボパピプペポ"
    "ヴ",
    "ぁあいうえおかきくけこさしすせそたちつてとなにぬねの"
    "はひふへほまみむめもやゆよらりるれろわをん"
    "っゃゅょゎ"
    "がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽ"
    "ゔ",
)


def kata_to_hira(s: str) -> str:
    return s.translate(KATAKANA_TO_HIRAGANA)


def is_kanji(ch: str) -> bool:
    cp = ord(ch)
    return 0x4E00 <= cp <= 0x9FFF or 0x3400 <= cp <= 0x4DBF or 0xF900 <= cp <= 0xFAFF


def parse_furigana_spans(word: str, spans_str: str) -> list[tuple[int, str]]:
    """Return list of (kanji_position_in_word, reading_in_hiragana)."""
    results = []
    for span in spans_str.split(";"):
        span = span.strip()
        if not span:
            continue
        pos_str, reading = span.split(":", 1)
        if "-" in pos_str:
            start_s, end_s = pos_str.split("-", 1)
            start, end = int(start_s), int(end_s)
        else:
            start = end = int(pos_str)
        reading_hira = kata_to_hira(reading)
        for pos in range(start, end + 1):
            if pos < len(word) and is_kanji(word[pos]):
                results.append((pos, reading_hira))
    return results


def build_alive_readings(path: Path) -> dict[str, set[str]]:
    """Phase 1: Parse JmdictFurigana.txt → { kanji_char: set of hiragana readings }."""
    alive: dict[str, set[str]] = defaultdict(set)
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n\r")
            if not line or "|" not in line:
                continue
            parts = line.split("|")
            if len(parts) < 3:
                continue
            word = parts[0]
            spans_str = parts[2]
            if not spans_str:
                continue
            for _pos, reading in parse_furigana_spans(word, spans_str):
                alive[word[_pos]].add(reading)
    return alive


def build_furigana_lookup(path: Path) -> dict[str, list[tuple[str, str]]]:
    """Build word → [(full_reading, spans_str), ...] from JmdictFurigana."""
    lookup: dict[str, list[tuple[str, str]]] = defaultdict(list)
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n\r")
            if not line or "|" not in line:
                continue
            parts = line.split("|")
            if len(parts) < 3:
                continue
            word = parts[0]
            full_reading = parts[1]
            spans_str = parts[2]
            lookup[word].append((full_reading, spans_str))
    return lookup
