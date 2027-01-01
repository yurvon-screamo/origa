"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    TEST_WORDS,  # noqa: F401
    verify_index,  # noqa: F401
)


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
