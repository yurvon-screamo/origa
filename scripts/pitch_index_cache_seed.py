"""Seeding the mp3->opus cache from the currently deployed index.

Replicates the old index's word -> (source, mp3, pitch) mapping from
the furigana readings and the database lookups (nhk16 wins over
daijisen), then reads the current index for the pairs whose pitch
still matches. The conversion itself lives in pitch_audio_conversion.
"""

from __future__ import annotations

from pitch_index_sources import _has_kanji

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


def build_mp3_opus_cache(
    current_entries: dict[str, dict],
    old_mapping: dict[str, tuple[str, str, int | None]],
) -> dict[tuple[str, str], str]:
    """Build (source, mp3_file) -> opus_hash from current index."""
    print("Building mp3->opus cache from current index...")
    cache: dict[tuple[str, str], str] = {}
    matched = 0

    for word, (source, mp3_file, pitch) in old_mapping.items():
        if word in current_entries:
            entry = current_entries[word]
            if entry.get("p") == pitch:
                opus_hash = entry["f"].replace(".opus", "")
                cache[(source, mp3_file)] = opus_hash
                matched += 1

    print(
        f"  Cache: {len(cache)} unique (source, mp3_file) -> opus mappings, "
        f"{matched} word matches"
    )
    return cache
