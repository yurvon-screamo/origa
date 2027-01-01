"""Part of audit_kanji_readings.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_kanji_readings_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    KATAKANA_TO_HIRAGANA,  # noqa: F401
    kata_to_hira,  # noqa: F401
    is_kanji,  # noqa: F401
    parse_furigana_spans,  # noqa: F401
)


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
