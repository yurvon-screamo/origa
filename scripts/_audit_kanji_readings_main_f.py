"""Loop sections of audit_kanji_readings.main, extracted without behavior change (uwuwu#3493)."""

from _audit_kanji_readings_a import kata_to_hira, word_covers_reading
from _audit_kanji_readings_b import reading_matches_kun, reading_matches_on


def _filter_dead_on_kun(
    entry,
    kanji,
    alive_set,
    change,
    removed_readings_detail,
    total_on_removed,
    total_kun_removed,
):
    new_on = []
    for r in entry["on_readings"]:
        r_hira = kata_to_hira(r)
        if alive_set and reading_matches_on(r_hira, alive_set):
            new_on.append(r)
        else:
            change["readings_removed"].append({"reading": r, "type": "on"})
            removed_readings_detail.append(
                {
                    "kanji": kanji,
                    "reading": r,
                    "type": "on",
                    "reason": "dead_in_jmdict",
                }
            )
            total_on_removed += 1

    new_kun = []
    for r in entry["kun_readings"]:
        if alive_set and reading_matches_kun(r, alive_set):
            new_kun.append(r)
        else:
            change["readings_removed"].append({"reading": r, "type": "kun"})
            removed_readings_detail.append(
                {
                    "kanji": kanji,
                    "reading": r,
                    "type": "kun",
                    "reason": "dead_in_jmdict",
                }
            )
            total_kun_removed += 1
    return new_on, new_kun, total_on_removed, total_kun_removed


def _covered_reading_indices(
    all_remaining_readings, new_popular, kanji, furigana_lookup
):
    covered_readings: set[int] = set()
    for i, (reading, rtype) in enumerate(all_remaining_readings):
        r_hira = kata_to_hira(reading) if rtype == "on" else reading
        if any(
            word_covers_reading(w, kanji, r_hira, rtype, furigana_lookup)
            for w in new_popular
        ):
            covered_readings.add(i)
    return covered_readings


def _add_best_covering_words(
    uncovered,
    candidates,
    new_popular,
    change,
    kanji,
    furigana_lookup,
    covered_readings,
    total_words_added,
):
    for idx, reading, rtype in uncovered:
        r_hira = kata_to_hira(reading) if rtype == "on" else reading
        best_word = None
        best_priority = 999
        for w, p in candidates:
            if w in new_popular:
                continue
            if word_covers_reading(w, kanji, r_hira, rtype, furigana_lookup):
                if p < best_priority:
                    best_word = w
                    best_priority = p
        if best_word:
            new_popular.append(best_word)
            change["words_added"].append(best_word)
            total_words_added += 1
            covered_readings.add(idx)
    return total_words_added


def _drop_still_uncovered(
    still_uncovered,
    new_on,
    new_kun,
    change,
    removed_readings_detail,
    kanji,
    total_on_removed,
    total_kun_removed,
):
    for idx, reading, rtype in still_uncovered:
        if rtype == "on":
            new_on.remove(reading)
            total_on_removed += 1
        else:
            new_kun.remove(reading)
            total_kun_removed += 1
        change["readings_removed"].append({"reading": reading, "type": rtype})
        removed_readings_detail.append(
            {
                "kanji": kanji,
                "reading": reading,
                "type": rtype,
                "reason": "no_jlpt_covering_word",
            }
        )
    return total_on_removed, total_kun_removed
