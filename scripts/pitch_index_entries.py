"""Building v3 pitch index entries from the lookups and the audio map.

Four passes over the lookups, in order: composite "expression|reading"
keys, kana keys (the alphabetically first expression per reading),
kana-only words, then kanji keys from each word's primary furigana
reading and kana readings not yet indexed. A row whose (source, mp3)
has no opus conversion is skipped and counted.
"""

from __future__ import annotations

from pitch_index_sources import LookupRow, _has_kanji


class EntryBuilder:
    """Accumulates v3 entries and the no-audio skip count."""

    def __init__(self, file_map: dict[tuple[str, str], str]):
        self.file_map = file_map
        self.entries: dict[str, dict[str, str | int]] = {}
        self.no_audio = 0

    def add_entry(
        self,
        index_key: str,
        source: str,
        mp3_file: str,
        pitch: int | None,
    ) -> None:
        pair = (source, mp3_file)
        if pair not in self.file_map:
            self.no_audio += 1
            return
        opus_hash = self.file_map[pair]
        self.entries[index_key] = {
            "f": f"{opus_hash}.opus",
            "p": pitch,
        }

    def add_composite_keys(self, er_lookup: dict) -> None:
        """Pass 1: "expression|reading" for every pair whose parts differ."""
        for (expr, reading), (source, mp3_file, pitch) in er_lookup.items():
            if expr != reading:
                self.add_entry(f"{expr}|{reading}", source, mp3_file, pitch)

    def add_kana_keys(self, er_lookup: dict) -> None:
        """Pass 2: reading keys, alphabetically first expression wins."""
        reading_best_expr: dict[str, str] = {}
        reading_best_data: dict[str, LookupRow] = {}
        for (expr, reading), (source, mp3_file, pitch) in er_lookup.items():
            if reading not in reading_best_expr or expr < reading_best_expr[reading]:
                reading_best_expr[reading] = expr
                reading_best_data[reading] = (source, mp3_file, pitch)

        for reading, (source, mp3_file, pitch) in reading_best_data.items():
            self.add_entry(reading, source, mp3_file, pitch)

    def add_kana_only_words(self, kana_lookup: dict) -> None:
        """Kana-only entries (expression == reading, no kanji in word)."""
        for word, (source, mp3_file, pitch) in kana_lookup.items():
            if word not in self.entries:
                self.add_entry(word, source, mp3_file, pitch)

    def add_kanji_keys(self, furigana: dict, er_lookup: dict) -> None:
        """Pass 3: kanji keys "expression", primary reading from furigana."""
        for word, readings in furigana.items():
            if not _has_kanji(word):
                continue
            for reading in readings:
                pair = (word, reading)
                if pair in er_lookup:
                    source, mp3_file, pitch = er_lookup[pair]
                    self.add_entry(word, source, mp3_file, pitch)
                    break

    def add_furigana_kana_keys(self, furigana: dict, er_lookup: dict) -> None:
        """Pass 4: kana readings from furigana not yet in the index."""
        for word, readings in furigana.items():
            for reading in readings:
                if reading not in self.entries:
                    pair = (reading, reading)
                    if pair in er_lookup:
                        src, fp, pitch = er_lookup[pair]
                        self.add_entry(reading, src, fp, pitch)


def build_v3_entries(
    er_lookup: dict[tuple[str, str], LookupRow],
    kana_lookup: dict[str, LookupRow],
    furigana: dict[str, list[str]],
    file_map: dict[tuple[str, str], str],
) -> dict[str, dict[str, str | int]]:
    """Build v3 index entries with composite, kana, and kanji keys."""
    print("Building v3 index entries...")
    builder = EntryBuilder(file_map)
    builder.add_composite_keys(er_lookup)
    builder.add_kana_keys(er_lookup)
    builder.add_kana_only_words(kana_lookup)
    builder.add_kanji_keys(furigana, er_lookup)
    builder.add_furigana_kana_keys(furigana, er_lookup)
    print(f"  Entries: {len(builder.entries)}, skipped (no audio): {builder.no_audio}")
    return builder.entries
