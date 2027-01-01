"""Part of audit_kanji_readings.py: _main_part_9, extracted without behavior change (uwuwu#3493)."""


def _main_part_9(change, chunks, entry, jlpt_word_set, new_kun, total_words_removed):
    alive_kun_backup = list(new_kun)
    new_popular = []
    for w in entry.get("popular_words", []):
        if (
            w in chunks
            and chunks[w].get("russian_translation", "").strip()
            and w in jlpt_word_set
        ):
            new_popular.append(w)
        else:
            change["words_removed"].append(w)
            total_words_removed += 1
    return (alive_kun_backup, new_popular, total_words_removed, w)
