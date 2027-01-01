"""Part of audit_kanji_readings.py: _main_part_15, extracted without behavior change (uwuwu#3493)."""

from _audit_kanji_readings_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    JLPT_ORDER,  # noqa: F401
    jlpt_priority,  # noqa: F401
)


def _main_part_15(chunks, jlpt, jlpt_lists, kanji, lvl, new_popular, w):
    candidates: list[tuple[str, int]] = []
    for lvl in JLPT_ORDER:
        lvl_words = jlpt_lists.get(lvl, [])
        for w in lvl_words:
            if (
                w in chunks
                and kanji in w
                and chunks[w].get("russian_translation", "").strip()
            ):
                if w not in new_popular and w not in [c[0] for c in candidates]:
                    priority = abs(jlpt_priority(jlpt) - jlpt_priority(lvl))
                    candidates.append((w, priority))
    return (candidates, w)
