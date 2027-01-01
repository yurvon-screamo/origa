"""Part of audit_kanji_readings.py: _main_part_23, extracted without behavior change (uwuwu#3493)."""


def _main_part_23(
    candidates,
    change,
    chunks,
    final_readings_count,
    kanji,
    new_popular,
    total_words_added,
    w,
):
    words_needed = max(final_readings_count, 1)
    if len(new_popular) < words_needed:
        candidates.sort(key=lambda x: (x[1], x[0]))
        for w, _p in candidates:
            if len(new_popular) >= words_needed:
                break
            if w not in new_popular:
                new_popular.append(w)
                change["words_added"].append(w)
                total_words_added += 1
    if not new_popular:
        fallback = [
            w
            for w in chunks
            if kanji in w and chunks[w].get("russian_translation", "").strip()
        ]
        if fallback:
            new_popular.append(fallback[0])
            change["words_added"].append(fallback[0])
            total_words_added += 1
    return (total_words_added, w)
