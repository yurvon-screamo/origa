"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _has_kanji,  # noqa: F401
)


def build_v3_entries(
    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]],
    kana_lookup: dict[str, tuple[str, str, int | None]],
    furigana: dict[str, list[str]],
    file_map: dict[tuple[str, str], str],
) -> dict[str, dict[str, str | int]]:
    """Build v3 index entries with composite, kana, and kanji keys."""
    print("Building v3 index entries...")
    entries: dict[str, dict[str, str | int]] = {}
    no_audio = 0

    def add_entry(
        index_key: str,
        source: str,
        mp3_file: str,
        pitch: int | None,
    ) -> None:
        nonlocal no_audio
        pair = (source, mp3_file)
        if pair not in file_map:
            no_audio += 1
            return
        opus_hash = file_map[pair]
        entries[index_key] = {
            "f": f"{opus_hash}.opus",
            "p": pitch,
        }

    # Pass 1: Composite keys "expression|reading" for ALL (expression, reading) pairs
    for (expr, reading), (source, mp3_file, pitch) in er_lookup.items():
        if expr != reading:
            add_entry(f"{expr}|{reading}", source, mp3_file, pitch)

    # Pass 2: Kana keys "reading" — first expression (alphabetically) for each reading
    reading_best_expr: dict[str, str] = {}
    reading_best_data: dict[str, tuple[str, str, int | None]] = {}
    for (expr, reading), (source, mp3_file, pitch) in er_lookup.items():
        if reading not in reading_best_expr or expr < reading_best_expr[reading]:
            reading_best_expr[reading] = expr
            reading_best_data[reading] = (source, mp3_file, pitch)

    for reading, (source, mp3_file, pitch) in reading_best_data.items():
        add_entry(reading, source, mp3_file, pitch)

    # Kana-only entries (expression == reading, no kanji in word)
    for word, (source, mp3_file, pitch) in kana_lookup.items():
        if word not in entries:
            add_entry(word, source, mp3_file, pitch)

    # Pass 3: Kanji keys "expression" — primary reading from furigana
    for word, readings in furigana.items():
        if not _has_kanji(word):
            continue
        for reading in readings:
            pair = (word, reading)
            if pair in er_lookup:
                source, mp3_file, pitch = er_lookup[pair]
                add_entry(word, source, mp3_file, pitch)
                break

    # Pass 4: Kana readings from furigana not yet in the index
    for word, readings in furigana.items():
        for reading in readings:
            if reading not in entries:
                pair = (reading, reading)
                if pair in er_lookup:
                    src, fp, pitch = er_lookup[pair]
                    add_entry(reading, src, fp, pitch)

    print(f"  Entries: {len(entries)}, skipped (no audio): {no_audio}")
    return entries
