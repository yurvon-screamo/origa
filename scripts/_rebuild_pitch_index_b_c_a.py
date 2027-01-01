"""Part of _rebuild_pitch_index_b_c.py, extracted without behavior change (uwuwu#3493)."""

def _check_word_readings(word, entries, furigana, er_lookup):
    """Composite/kana checks for one word; False when a composite is missing or mismatched."""
    ok = True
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
                    ok = False
            else:
                print(f"    composite '{composite}': MISSING")
                ok = False

        if kana_entry:
            print(
                f"    kana '{reading}': f={kana_entry['f']}, p={kana_entry['p']}"
            )
        else:
            print(f"    kana '{reading}': MISSING (may be expected)")

    return ok

def _report_primary_reading(word, furigana, er_lookup, entries, kanji_entry):
    """Prints when the kanji entry's primary reading matches a composite."""
    for reading in furigana[word]:
        pair = (word, reading)
        if pair in er_lookup:
            comp_entry = entries.get(f"{word}|{reading}")
            if comp_entry and comp_entry["f"] == kanji_entry["f"]:
                print(f"    kanji '{word}' uses reading '{reading}' (primary)")
                break
