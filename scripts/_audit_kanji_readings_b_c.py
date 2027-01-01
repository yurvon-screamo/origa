"""Part of _audit_kanji_readings_b.py, extracted without behavior change (uwuwu#3493)."""

from collections import defaultdict
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_kanji_readings_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    KATAKANA_TO_HIRAGANA,  # noqa: F401
    kata_to_hira,  # noqa: F401
    is_kanji,  # noqa: F401
    parse_furigana_spans,  # noqa: F401
    word_covers_reading,  # noqa: F401
)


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


def reading_matches_on(on_hira: str, alive_set: set[str]) -> bool:
    """Check if an ON reading (converted to hiragana) matches any alive reading."""
    for alive in alive_set:
        if alive == on_hira:
            return True
        if alive.startswith(on_hira) or on_hira.startswith(alive):
            return True
    return False
