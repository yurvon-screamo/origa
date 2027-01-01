"""Part of _rebuild_pitch_index_f.py, extracted without behavior change (uwuwu#3493)."""

import json
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    ROOT,  # noqa: F401
    DB_PATH,  # noqa: F401
    VALID_SOURCES,  # noqa: F401
    PITCH_RE,  # noqa: F401
    _extract_pitch,  # noqa: F401
    load_db_lookups,  # noqa: F401
)

HASH_CACHE_PATH = ROOT / "tmp" / "pitch_sources" / "hash_cache.json"


def load_hash_cache() -> dict[str, str]:
    """Load persistent hash cache from disk. Key: 'source|mp3_file', value: opus_hash."""
    if not HASH_CACHE_PATH.exists():
        return {}
    with open(HASH_CACHE_PATH, encoding="utf-8") as fh:
        data = json.load(fh)
    print(f"  Loaded persistent cache: {len(data)} entries")
    return data


def save_hash_cache(cache: dict[str, str]) -> None:
    """Save persistent hash cache to disk."""
    HASH_CACHE_PATH.parent.mkdir(parents=True, exist_ok=True)
    with open(HASH_CACHE_PATH, "w", encoding="utf-8") as fh:
        json.dump(cache, fh, ensure_ascii=False, separators=(",", ":"))
