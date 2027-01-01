"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _has_kanji,  # noqa: F401
    build_v3_entries,  # noqa: F401
)

SOURCE_PRIORITY: dict[str, int] = {"nhk16": 0, "daijisen": 1}


def build_old_index_mapping(
    furigana: dict[str, list[str]],
    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]],
    kana_lookup: dict[str, tuple[str, str, int | None]],
) -> dict[str, tuple[str, str, int | None]]:
    """Replicate old script logic to produce word -> (source, mp3_file, pitch)."""
    print("  Replicating old index mapping for cache...")

    def upsert(
        store: dict[str, tuple[str, str, int | None]],
        word: str,
        source: str,
        fp: str,
        pitch: int | None,
    ) -> None:
        if word not in store:
            store[word] = (source, fp, pitch)
        elif SOURCE_PRIORITY.get(source, 99) < SOURCE_PRIORITY.get(store[word][0], 99):
            store[word] = (source, fp, pitch)

    result: dict[str, tuple[str, str, int | None]] = {}

    for word, readings in furigana.items():
        if not _has_kanji(word):
            continue
        kanji_set = False
        for reading in readings:
            key = (word, reading)
            if key in er_lookup:
                src, fp, pitch = er_lookup[key]
                if not kanji_set:
                    upsert(result, word, src, fp, pitch)
                    kanji_set = True
                upsert(result, reading, src, fp, pitch)

    for word, (src, fp, pitch) in kana_lookup.items():
        if word not in result:
            result[word] = (src, fp, pitch)

    for word, readings in furigana.items():
        for reading in readings:
            if reading not in result:
                key = (reading, reading)
                if key in er_lookup:
                    src, fp, pitch = er_lookup[key]
                    result[reading] = (src, fp, pitch)

    print(f"  Old mapping: {len(result)} entries")
    return result
