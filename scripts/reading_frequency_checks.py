"""Checks of a computed per-reading frequency map.

Coverage (every reading has an entry), the spotlight anchors (known
kanji/reading bounds from the analyze script's output) and the
over-count sanity bound. Pure predicates over the freq map; computing
the map and applying it stay in enrich_kanji_reading_frequencies.
"""

from __future__ import annotations

RARE_THRESHOLD = 5

# Anchors derived from analyze_reading_frequencies.py spotlight output.
SPOTLIGHT: list[tuple[str, str, str, int, bool]] = [
    ("生", "セイ", "on", 1000, False),
    ("生", "なる", "kun", 10, False),
    ("中", "うち", "kun", 1, False),
    ("子", "ね", "kun", 1, False),
    ("上", "ショウ", "on", 1, False),
    ("厳", "おごそか", "kun", 0, True),
    ("厳", "いかめしい", "kun", 0, True),
]


def validate_coverage(
    kanji_list: list[dict], freq_map: dict[str, dict[str, int]]
) -> list[str]:
    """Coverage post-condition: every reading has a frequency entry."""
    errors: list[str] = []
    for entry in kanji_list:
        kanji = entry["kanji"]
        all_readings = set(entry["on_readings"]) | set(entry["kun_readings"])
        freqs = freq_map.get(kanji, {})
        missing = all_readings - set(freqs.keys())
        extra = set(freqs.keys()) - all_readings
        if missing:
            errors.append(f"  {kanji}: missing frequencies for {sorted(missing)}")
        if extra:
            errors.append(
                f"  {kanji}: frequency map has stale keys not in readings: {sorted(extra)}"
            )
    return errors


def validate_spotlight(freq_map: dict[str, dict[str, int]]) -> list[str]:
    """Spotlight anchors: known kanji/reading frequency bounds."""
    errors: list[str] = []
    for kanji, reading, _rtype, min_freq, expected_rare in SPOTLIGHT:
        freq = freq_map.get(kanji, {}).get(reading)
        if freq is None:
            errors.append(f"  spotlight {kanji}/{reading}: not in frequency map")
            continue
        if freq < min_freq:
            errors.append(
                f"  spotlight {kanji}/{reading}: freq={freq} < expected min {min_freq}"
            )
        is_rare = freq <= RARE_THRESHOLD
        if is_rare != expected_rare:
            errors.append(
                f"  spotlight {kanji}/{reading}: rare={is_rare}, expected={expected_rare} "
                f"(freq={freq}, threshold={RARE_THRESHOLD})"
            )
    return errors


def sanity_overcount(
    kanji_list: list[dict],
    freq_map: dict[str, dict[str, int]],
    words_by_kanji: dict[str, list[str]],
) -> list[str]:
    """Warn if sum(freq) exceeds corpus_words for a kanji.

    One corpus word can contribute to multiple readings of the same kanji only
    if it contains the kanji multiple times (rare). Anything beyond that hints
    at prefix-match inflation from word_covers_reading.
    """
    warnings: list[str] = []
    for entry in kanji_list:
        kanji = entry["kanji"]
        freqs = freq_map.get(kanji, {})
        total = sum(freqs.values())
        corpus_n = len(words_by_kanji.get(kanji, []))
        # Allow 2x headroom: a word with this kanji twice can cover 2 readings.
        if total > corpus_n * 2 and corpus_n > 0:
            warnings.append(
                f"  {kanji}: sum(freq)={total} > 2x corpus_words={corpus_n} "
                f"(possible prefix-match inflation)"
            )
    return warnings
