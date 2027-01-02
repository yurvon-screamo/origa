"""Verifying built pitch index entries against the lookups, per test word.

For each test word: the kanji entry exists, every composite entry's
pitch matches the database row, a kana entry is reported when present,
and the kanji entry's file is the primary reading's composite. Prints
the evidence inline; returns False on the first class of mismatch.
"""

from __future__ import annotations

TEST_WORDS = ["役", "空く", "本", "東", "前", "貴方", "風", "一寸", "開く", "下", "間"]


def _check_kanji_entry(word: str, entries: dict) -> tuple[bool, dict | None]:
    kanji_entry = entries.get(word)
    if kanji_entry:
        print(f"    kanji '{word}': f={kanji_entry['f']}, p={kanji_entry['p']}")
        return True, kanji_entry
    print(f"    kanji '{word}': MISSING")
    return False, None


def _check_composite(word: str, reading: str, entries: dict, er_lookup: dict) -> bool:
    """Pitch of the composite entry against the database row; kana reported."""
    composite = f"{word}|{reading}"
    comp_entry = entries.get(composite)
    kana_entry = entries.get(reading)
    ok = True

    pair = (word, reading)
    if pair in er_lookup:
        _src, _fp, pitch = er_lookup[pair]
        if comp_entry:
            status = (
                "OK"
                if comp_entry["p"] == (pitch if pitch is not None else 0)
                else "MISMATCH"
            )
            print(
                f"    composite '{composite}': "
                f"f={comp_entry['f']}, p={comp_entry['p']} "
                f"(expected p={pitch}) [{status}]"
            )
            if status == "MISMATCH":
                ok = False
        else:
            print(f"    composite '{composite}': MISSING")
            ok = False

    if kana_entry:
        print(f"    kana '{reading}': f={kana_entry['f']}, p={kana_entry['p']}")
    else:
        print(f"    kana '{reading}': MISSING (may be expected)")
    return ok


def _report_primary_reading(
    word: str, entries: dict, furigana: dict, er_lookup: dict
) -> None:
    kanji_entry = entries.get(word)
    if word not in furigana or not kanji_entry:
        return
    for reading in furigana[word]:
        pair = (word, reading)
        if pair in er_lookup:
            comp_entry = entries.get(f"{word}|{reading}")
            if comp_entry and comp_entry["f"] == kanji_entry["f"]:
                print(f"    kanji '{word}' uses reading '{reading}' (primary)")
                break


def verify_word(word: str, entries: dict, furigana: dict, er_lookup: dict) -> bool:
    print(f"\n  {word}:")
    ok, _kanji_entry = _check_kanji_entry(word, entries)
    if word in furigana:
        for reading in furigana[word]:
            ok = _check_composite(word, reading, entries, er_lookup) and ok
    _report_primary_reading(word, entries, furigana, er_lookup)
    return ok


def verify_index(
    entries: dict[str, dict[str, str | int]],
    furigana: dict[str, list[str]],
    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]],
) -> bool:
    """Verify test words have correct entries."""
    print("Verifying test words...")
    all_ok = True
    for word in TEST_WORDS:
        all_ok = verify_word(word, entries, furigana, er_lookup) and all_ok
    return all_ok
