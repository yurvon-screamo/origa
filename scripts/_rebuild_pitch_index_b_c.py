"""Part of _rebuild_pitch_index_b.py, extracted without behavior change (uwuwu#3493)."""

from _rebuild_pitch_index_b_c_a import _check_word_readings, _report_primary_reading  # noqa: E402 (uwuwu#3493)

TEST_WORDS = ["役", "空く", "本", "東", "前", "貴方", "風", "一寸", "開く", "下", "間"]


def verify_index(
    entries: dict[str, dict[str, str | int]],
    furigana: dict[str, list[str]],
    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]],
) -> bool:
    """Verify test words have correct entries."""
    print("Verifying test words...")
    all_ok = True

    for word in TEST_WORDS:
        print(f"\n  {word}:")
        kanji_entry = entries.get(word)
        if kanji_entry:
            print(f"    kanji '{word}': f={kanji_entry['f']}, p={kanji_entry['p']}")
        else:
            print(f"    kanji '{word}': MISSING")
            all_ok = False

        if word in furigana:
            if not _check_word_readings(word, entries, furigana, er_lookup):
                all_ok = False
        _report_primary_reading(word, furigana, er_lookup, entries, kanji_entry)

    return all_ok
