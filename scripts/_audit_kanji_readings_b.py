"""Part of audit_kanji_readings.py, extracted without behavior change (uwuwu#3493)."""

from collections import defaultdict
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_kanji_readings_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    KATAKANA_TO_HIRAGANA,  # noqa: F401
    kata_to_hira,  # noqa: F401
    is_kanji,  # noqa: F401
    parse_furigana_spans,  # noqa: F401
    word_covers_reading,  # noqa: F401
)
from _audit_kanji_readings_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    build_alive_readings,  # noqa: F401
    reading_matches_on,  # noqa: F401
)


def reading_matches_kun(kun: str, alive_set: set[str]) -> bool:
    """Check if a KUN reading matches any alive reading."""
    prefix = kun.split(".")[0] if "." in kun else kun
    for alive in alive_set:
        if alive.startswith(prefix) or prefix.startswith(alive):
            return True
    return False


def build_furigana_lookup(path: Path) -> dict[str, list[tuple[str, str]]]:
    """Build word → [(full_reading, spans_str), ...] from JmdictFurigana."""
    lookup: dict[str, list[tuple[str, str]]] = defaultdict(list)
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n\r")
            if not line or "|" not in line:
                continue
            parts = line.split("|")
            if len(parts) < 3:
                continue
            word = parts[0]
            full_reading = parts[1]
            spans_str = parts[2]
            lookup[word].append((full_reading, spans_str))
    return lookup
