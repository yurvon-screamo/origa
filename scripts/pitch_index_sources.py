"""Source data of the pitch index rebuild: furigana, entries.db, old mapping.

Reads the two source corpora: JmdictFurigana readings and the
nhk16/daijisen entries database, as the lookups the index is built from.
Seeding the conversion cache from the current index lives in
pitch_index_cache_seed.
"""

from __future__ import annotations

import re
import sqlite3
from pathlib import Path

from _cdn_corpus import corpus_dir

ROOT = Path(__file__).resolve().parent.parent
DB_PATH = ROOT / "tmp" / "pitch_sources" / "entries.db"
FURIGANA_PATH = corpus_dir() / "dictionaries" / "JmdictFurigana.txt"
NHK_MEDIA = ROOT / "tmp" / "nhk_extract" / "nhk16" / "media"
DAIJISEN_MEDIA = ROOT / "tmp" / "daijisen_extract" / "daijisen" / "media"

VALID_SOURCES = {"nhk16", "daijisen"}
PITCH_RE = re.compile(r"\[(\d+)\]")
MEDIA_DIRS: dict[str, Path] = {
    "nhk16": NHK_MEDIA,
    "daijisen": DAIJISEN_MEDIA,
}

# (source, mp3 file, pitch) of one lookup row.
LookupRow = tuple[str, str, int | None]


def _has_kanji(text: str) -> bool:
    for ch in text:
        cp = ord(ch)
        if 0x4E00 <= cp <= 0x9FFF or 0x3400 <= cp <= 0x4DBF or 0xF900 <= cp <= 0xFAFF:
            return True
    return False


def _extract_pitch(display: str | None) -> int | None:
    if not display:
        return None
    m = PITCH_RE.search(display)
    return int(m.group(1)) if m else None


def parse_furigana() -> dict[str, list[str]]:
    """Load JmdictFurigana.txt -> {word: [reading1, reading2, ...]} (ordered)."""
    print("Parsing furigana dictionary...")
    result: dict[str, list[str]] = {}
    with open(FURIGANA_PATH, encoding="utf-8-sig") as fh:
        for line in fh:
            parts = line.strip().split("|")
            if len(parts) < 2:
                continue
            word, reading = parts[0], parts[1]
            readings = result.setdefault(word, [])
            if reading not in readings:
                readings.append(reading)
    print(f"  {len(result)} words loaded")
    return result


def load_db_lookups() -> tuple[
    dict[tuple[str, str], tuple[str, str, int | None]],
    dict[str, tuple[str, str, int | None]],
]:
    """Load entries.db -> er_lookup and kana_lookup."""
    print("Loading entries from database...")
    conn = sqlite3.connect(str(DB_PATH))

    ph = ",".join("?" for _ in VALID_SOURCES)
    order_case = (
        "CASE source "
        "WHEN 'nhk16' THEN 0 WHEN 'daijisen' THEN 1 "
        "WHEN 'shinmeikai8' THEN 2 WHEN 'jpod' THEN 3 END"
    )

    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]] = {}
    cur = conn.execute(
        f"SELECT expression, reading, source, file, display "
        f"FROM entries "
        f"WHERE source IN ({ph}) AND reading IS NOT NULL "
        f"ORDER BY {order_case}, id",
        list(VALID_SOURCES),
    )
    total = 0
    for expr, reading, src, fp, display in cur:
        total += 1
        key = (expr, reading)
        if key not in er_lookup:
            er_lookup[key] = (src, fp, _extract_pitch(display))
    print(f"  {total} rows -> {len(er_lookup)} unique (expression, reading) pairs")

    kana_lookup: dict[str, tuple[str, str, int | None]] = {}
    cur2 = conn.execute(
        f"SELECT expression, source, file, display "
        f"FROM entries "
        f"WHERE expression = reading AND source IN ({ph}) "
        f"ORDER BY {order_case}, id",
        list(VALID_SOURCES),
    )
    for word, src, fp, display in cur2:
        if _has_kanji(word):
            continue
        if word not in kana_lookup:
            kana_lookup[word] = (src, fp, _extract_pitch(display))
    print(f"  {len(kana_lookup)} kana-only entries")

    conn.close()
    return er_lookup, kana_lookup
