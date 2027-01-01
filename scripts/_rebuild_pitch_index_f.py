"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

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
from _rebuild_pitch_index_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FURIGANA_PATH,  # noqa: F401
    NHK_MEDIA,  # noqa: F401
    DAIJISEN_MEDIA,  # noqa: F401
    MEDIA_DIRS,  # noqa: F401
    check_prerequisites,  # noqa: F401
    parse_furigana,  # noqa: F401
    resolve_mp3_path,  # noqa: F401
)
from _rebuild_pitch_index_f_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    AUDIO_DIR,  # noqa: F401
    HASH_LEN,  # noqa: F401
    convert_mp3_to_opus,  # noqa: F401
)
from _rebuild_pitch_index_f_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    HASH_CACHE_PATH,  # noqa: F401
    load_hash_cache,  # noqa: F401
    save_hash_cache,  # noqa: F401
)


CACHE_SAVE_INTERVAL = 5000


def process_all_audio(
    er_lookup: dict[tuple[str, str], tuple[str, str, int | None]],
    kana_lookup: dict[str, tuple[str, str, int | None]],
    cache: dict[tuple[str, str], str],
) -> dict[tuple[str, str], str]:
    """Convert all needed mp3->opus, using cache where possible."""
    print("Processing audio files...")
    AUDIO_DIR.mkdir(parents=True, exist_ok=True)

    all_pairs: set[tuple[str, str]] = set()
    for src, fp, _ in er_lookup.values():
        all_pairs.add((src, fp))
    for src, fp, _ in kana_lookup.values():
        all_pairs.add((src, fp))

    # Load persistent cache and merge with in-memory cache
    persistent = load_hash_cache()
    file_map: dict[tuple[str, str], str] = {}
    for key_str, opus_hash in persistent.items():
        parts = key_str.split("|", 1)
        if len(parts) == 2:
            file_map[(parts[0], parts[1])] = opus_hash

    # Merge in-memory cache (from current index) — may have newer data
    for pair, opus_hash in cache.items():
        file_map[pair] = opus_hash

    print(f"  Total unique (source, mp3_file) pairs: {len(all_pairs)}")
    cached_count = sum(1 for p in all_pairs if p in file_map)
    print(f"  Cache hits (persistent + index): {cached_count}")

    to_convert = [p for p in all_pairs if p not in file_map]
    print(f"  Need to convert: {len(to_convert)}")

    if not to_convert:
        print("  All audio already cached!")
        return file_map

    failed = 0
    converted = 0
    for idx, (source, mp3_file) in enumerate(to_convert):
        mp3_path = resolve_mp3_path(source, mp3_file)
        if mp3_path is None:
            failed += 1
            if failed <= 20:
                print(f"  WARNING: mp3 not found: {source}/{mp3_file}")
            continue

        opus_hash, err = convert_mp3_to_opus(mp3_path)
        if err:
            failed += 1
            if failed <= 20:
                print(f"  WARNING: {err}")
        elif opus_hash:
            file_map[(source, mp3_file)] = opus_hash
            converted += 1

        # Periodic cache save for resume capability
        if (idx + 1) % CACHE_SAVE_INTERVAL == 0:
            print(
                f"  Progress: {idx + 1}/{len(to_convert)} "
                f"(converted: {converted}, failed: {failed})"
            )
            persistent_out = {f"{s}|{f}": h for (s, f), h in file_map.items()}
            save_hash_cache(persistent_out)

    # Final save
    persistent_out = {f"{s}|{f}": h for (s, f), h in file_map.items()}
    save_hash_cache(persistent_out)

    print(
        f"  Audio done: {len(file_map)} total mappings, "
        f"{converted} new conversions, {failed} failures"
    )
    return file_map
