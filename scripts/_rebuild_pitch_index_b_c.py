"""Part of _rebuild_pitch_index_b.py, extracted without behavior change (uwuwu#3493)."""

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
            for reading in furigana[word]:
                composite = f"{word}|{reading}"
                comp_entry = entries.get(composite)
                kana_entry = entries.get(reading)

                pair = (word, reading)
                if pair in er_lookup:
                    src, fp, pitch = er_lookup[pair]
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
                            all_ok = False
                    else:
                        print(f"    composite '{composite}': MISSING")
                        all_ok = False

                if kana_entry:
                    print(
                        f"    kana '{reading}': f={kana_entry['f']}, p={kana_entry['p']}"
                    )
                else:
                    print(f"    kana '{reading}': MISSING (may be expected)")

        if word in furigana and kanji_entry:
            for reading in furigana[word]:
                pair = (word, reading)
                if pair in er_lookup:
                    comp_entry = entries.get(f"{word}|{reading}")
                    if comp_entry and comp_entry["f"] == kanji_entry["f"]:
                        print(f"    kanji '{word}' uses reading '{reading}' (primary)")
                        break

    return all_ok
