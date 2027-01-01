#!/usr/bin/env python3
"""Rebuild pitch audio index v3 with composite keys.

Reads entries.db (nhk16 + daijisen), combines with JmdictFurigana readings,
converts mp3->opus via ffmpeg, produces cdn/pitch/index.json v3 + audio/*.opus.

Persistent hash cache at tmp/pitch_sources/hash_cache.json allows resume.

Usage:
    python scripts/rebuild_pitch_index.py
"""

import hashlib
import json
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path
from _cdn_corpus import corpus_dir
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _rebuild_pitch_index_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _has_kanji,
    build_v3_entries,
)
from _rebuild_pitch_index_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    TEST_WORDS,
    build_mp3_opus_cache,
    verify_index,
)
from _rebuild_pitch_index_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    SOURCE_PRIORITY,
    build_old_index_mapping,
)
from _rebuild_pitch_index_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    ROOT,
    DB_PATH,
    VALID_SOURCES,
    PITCH_RE,
    _extract_pitch,
    load_db_lookups,
)
from _rebuild_pitch_index_e import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    FURIGANA_PATH,
    NHK_MEDIA,
    DAIJISEN_MEDIA,
    MEDIA_DIRS,
    check_prerequisites,
    parse_furigana,
    resolve_mp3_path,
)
from _rebuild_pitch_index_f import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    AUDIO_DIR,
    HASH_CACHE_PATH,
    HASH_LEN,
    CACHE_SAVE_INTERVAL,
    load_hash_cache,
    save_hash_cache,
    convert_mp3_to_opus,
    process_all_audio,
)








INDEX_PATH = corpus_dir() / "pitch" / "index.json"



































def deploy(entries: dict[str, dict[str, str | int]]) -> None:
    """Write index.json v3 with backup."""
    print("Deploying index.json v3...")

    if INDEX_PATH.exists():
        backup = INDEX_PATH.with_suffix(".json.bak")
        print(f"  Backup: {INDEX_PATH.name} -> {backup.name}")
        shutil.copy2(INDEX_PATH, backup)

    sorted_entries = dict(sorted(entries.items()))
    INDEX_PATH.parent.mkdir(parents=True, exist_ok=True)
    with open(INDEX_PATH, "w", encoding="utf-8") as fh:
        json.dump(
            {"v": 3, "total": len(sorted_entries), "entries": sorted_entries},
            fh,
            ensure_ascii=False,
            separators=(",", ":"),
        )
    print(f"  Written {INDEX_PATH} ({len(sorted_entries)} entries)")


def main() -> None:
    print("=" * 60)
    print("Origa Pitch Audio Index Rebuilder (v3 with composite keys)")
    print("=" * 60)

    try:
        check_prerequisites()
        furigana = parse_furigana()
        er_lookup, kana_lookup = load_db_lookups()

        # Build cache from current index
        print("\nLoading current index for cache...")
        current_index: dict[str, dict] = {}
        if INDEX_PATH.exists():
            with open(INDEX_PATH, encoding="utf-8") as fh:
                current_index = json.load(fh).get("entries", {})
            print(f"  Current index: {len(current_index)} entries")

        old_mapping = build_old_index_mapping(furigana, er_lookup, kana_lookup)
        cache = build_mp3_opus_cache(current_index, old_mapping)

        # Process audio (with persistent cache for resume)
        file_map = process_all_audio(er_lookup, kana_lookup, cache)

        # Build v3 index
        entries = build_v3_entries(er_lookup, kana_lookup, furigana, file_map)

        # Verify
        all_ok = verify_index(entries, furigana, er_lookup)

        # Deploy
        deploy(entries)

        # Summary
        print("\n" + "=" * 50)
        print("SUMMARY")
        print("=" * 50)
        print(f"  Total entries:  {len(entries)}")
        print(f"  Cache hits:     {len(cache)}")
        print(f"  Verification:   {'PASS' if all_ok else 'ISSUES FOUND'}")
        print("=" * 50)
        print(f"\nDONE. {len(entries)} entries -> {INDEX_PATH}")

        if not all_ok:
            print("\nWARNING: Some verification checks failed. See above for details.")

    except KeyboardInterrupt:
        print("\nInterrupted by user. Cache saved for resume.")
        sys.exit(130)


if __name__ == "__main__":
    main()
