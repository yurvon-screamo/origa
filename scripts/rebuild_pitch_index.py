#!/usr/bin/env python3
"""Rebuild pitch audio index v3 with composite keys.

Reads entries.db (nhk16 + daijisen), combines with JmdictFurigana readings,
converts mp3->opus via ffmpeg, produces cdn/pitch/index.json v3 + audio/*.opus.

Persistent hash cache at tmp/pitch_sources/hash_cache.json allows resume.

Usage:
    python scripts/rebuild_pitch_index.py

Sources and the old-mapping cache seed live in pitch_index_sources,
audio conversion in pitch_audio_conversion, entry building in
pitch_index_entries and verification in pitch_index_verify; this entry
checks prerequisites, orchestrates the run and deploys the index.
"""

import json
import shutil
import subprocess
import sys
from pathlib import Path

from _cdn_corpus import corpus_dir
from pitch_audio_conversion import process_all_audio
from pitch_index_entries import build_v3_entries
from pitch_index_cache_seed import build_mp3_opus_cache, build_old_index_mapping
from pitch_index_sources import (
    DB_PATH,
    FURIGANA_PATH,
    MEDIA_DIRS,
    load_db_lookups,
    parse_furigana,
)
from pitch_index_verify import verify_index

INDEX_PATH = corpus_dir() / "pitch" / "index.json"


def check_prerequisites() -> None:
    print("Checking prerequisites...")
    try:
        subprocess.run(["ffmpeg", "-version"], capture_output=True, check=True)
    except (subprocess.CalledProcessError, FileNotFoundError):
        print("ERROR: ffmpeg not found.", file=sys.stderr)
        sys.exit(1)

    for path in [DB_PATH, FURIGANA_PATH]:
        if not path.exists():
            print(f"ERROR: {path} not found", file=sys.stderr)
            sys.exit(1)

    for source, media_dir in MEDIA_DIRS.items():
        if not media_dir.exists():
            print(f"ERROR: {media_dir} not found (source: {source})", file=sys.stderr)
            sys.exit(1)

    print("Prerequisites OK.")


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


def load_current_index() -> dict[str, dict]:
    """Entries of the currently deployed index, {} when absent."""
    if not INDEX_PATH.exists():
        return {}
    with open(INDEX_PATH, encoding="utf-8") as fh:
        current_index = json.load(fh).get("entries", {})
    print(f"  Current index: {len(current_index)} entries")
    return current_index


def print_summary(entries: dict, cache: dict, all_ok: bool) -> None:
    print("\n" + "=" * 50)
    print("SUMMARY")
    print("=" * 50)
    print(f"  Total entries:  {len(entries)}")
    print(f"  Cache hits:     {len(cache)}")
    print(f"  Verification:   {'PASS' if all_ok else 'ISSUES FOUND'}")
    print("=" * 50)
    print(f"\nDONE. {len(entries)} entries -> {INDEX_PATH}")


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
        current_index = load_current_index()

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
        print_summary(entries, cache, all_ok)

        if not all_ok:
            print("\nWARNING: Some verification checks failed. See above for details.")

    except KeyboardInterrupt:
        print("\nInterrupted by user. Cache saved for resume.")
        sys.exit(130)


if __name__ == "__main__":
    main()
