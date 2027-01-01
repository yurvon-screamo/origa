"""Part of enrich_kanji_reading_frequencies.py, extracted without behavior change (uwuwu#3493)."""

from collections import defaultdict
import audit_kanji_readings as audit  # noqa: E402


def compute_frequencies(
    kanji_list: list[dict],
    furigana_lookup: dict[str, list[tuple[str, str]]],
    words_by_kanji: dict[str, list[str]],
) -> dict[str, dict[str, int]]:
    """Return { kanji_char: { reading: frequency } }."""
    result: dict[str, dict[str, int]] = {}
    for entry in kanji_list:
        kanji = entry["kanji"]
        corpus_words = words_by_kanji.get(kanji, [])
        freqs: dict[str, int] = {}

        for r in entry["on_readings"]:
            r_hira = audit.kata_to_hira(r)
            freq = sum(
                1
                for w in corpus_words
                if audit.word_covers_reading(w, kanji, r_hira, "on", furigana_lookup)
            )
            freqs[r] = freq

        for r in entry["kun_readings"]:
            r_hira = audit.kata_to_hira(r)
            freq = sum(
                1
                for w in corpus_words
                if audit.word_covers_reading(w, kanji, r_hira, "kun", furigana_lookup)
            )
            freqs[r] = freq

        result[kanji] = freqs
    return result


def build_words_by_kanji(
    furigana_lookup: dict[str, list[tuple[str, str]]],
) -> dict[str, list[str]]:
    """Index: kanji_char -> [words containing it]."""
    out: dict[str, list[str]] = defaultdict(list)
    for word in furigana_lookup:
        for ch in set(word):
            if 0x4E00 <= ord(ch) <= 0x9FFF:
                out[ch].append(word)
    return out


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
