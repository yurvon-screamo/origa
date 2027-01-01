"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

import re
import sqlite3
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _has_kanji,  # noqa: F401
    build_v3_entries,  # noqa: F401
)

ROOT = Path(__file__).resolve().parent.parent

DB_PATH = ROOT / "tmp" / "pitch_sources" / "entries.db"

VALID_SOURCES = {"nhk16", "daijisen"}

PITCH_RE = re.compile(r"\[(\d+)\]")


def _extract_pitch(display: str | None) -> int | None:
    if not display:
        return None
    m = PITCH_RE.search(display)
    return int(m.group(1)) if m else None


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
