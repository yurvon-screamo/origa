"""Part of audit_kanji_readings.py: _main_part_26, extracted without behavior change (uwuwu#3493)."""


def _main_part_26(
    change,
    changes_by_kanji,
    entry,
    kanji,
    kanji_modified,
    new_kanji_list,
    new_kun,
    new_on,
    new_popular,
):
    change["final_on_readings"] = new_on
    change["final_kun_readings"] = new_kun
    change["final_popular_words"] = new_popular
    modified = (
        new_on != entry["on_readings"]
        or new_kun != entry["kun_readings"]
        or new_popular != entry.get("popular_words", [])
    )
    if modified:
        kanji_modified += 1
    new_entry = dict(entry)
    new_entry["on_readings"] = new_on
    new_entry["kun_readings"] = new_kun
    new_entry["popular_words"] = new_popular
    new_kanji_list.append(new_entry)
    if modified:
        changes_by_kanji[kanji] = change
    return kanji_modified
