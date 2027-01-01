"""Part of enrich_kanji_reading_frequencies.py, extracted without behavior change (uwuwu#3493)."""

RARE_THRESHOLD = 5

SPOTLIGHT: list[tuple[str, str, str, int, bool]] = [
    ("生", "セイ", "on", 1000, False),
    ("生", "なる", "kun", 10, False),
    ("中", "うち", "kun", 1, False),
    ("子", "ね", "kun", 1, False),
    ("上", "ショウ", "on", 1, False),
    ("厳", "おごそか", "kun", 0, True),
    ("厳", "いかめしい", "kun", 0, True),
]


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
