"""mp3 -> opus conversion with the persistent hash cache.

Every needed (source, mp3) pair resolves to an opus hash: from the
persistent cache file, from the in-memory cache seeded by the current
index, or by converting now (ffmpeg libopus, 32k). The cache file is
rewritten periodically so an interrupted run resumes where it stopped.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

from _cdn_corpus import corpus_dir
from pitch_index_sources import MEDIA_DIRS

ROOT = Path(__file__).resolve().parent.parent
AUDIO_DIR = corpus_dir() / "pitch" / "audio"
HASH_CACHE_PATH = ROOT / "tmp" / "pitch_sources" / "hash_cache.json"
HASH_LEN = 16
CACHE_SAVE_INTERVAL = 5000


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


def resolve_mp3_path(source: str, db_file: str) -> Path | None:
    """Convert DB file reference to actual filesystem path."""
    media_dir = MEDIA_DIRS.get(source)
    if not media_dir:
        return None
    filename = db_file.removeprefix("media/")
    full_path = media_dir / filename
    return full_path if full_path.exists() else None


def convert_mp3_to_opus(mp3_path: Path) -> tuple[str | None, str]:
    """Convert a single mp3 file to opus. Returns (opus_hash, error_message)."""
    tmp_opus_file = tempfile.NamedTemporaryFile(suffix=".opus", delete=False)
    tmp_opus_file.close()
    tmp_opus = Path(tmp_opus_file.name)
    try:
        cmd = [
            "ffmpeg",
            "-loglevel",
            "error",
            "-i",
            str(mp3_path),
            "-c:a",
            "libopus",
            "-b:a",
            "32k",
            "-vn",
            "-y",
            str(tmp_opus),
        ]
        proc = subprocess.run(cmd, capture_output=True)
        if proc.returncode != 0:
            stderr = proc.stderr.decode("utf-8", errors="replace")[:300]
            return None, f"ffmpeg failed for {mp3_path.name}: {stderr}"

        opus_data = tmp_opus.read_bytes()
        sha = hashlib.sha256(opus_data).hexdigest()[:HASH_LEN]
        final_path = AUDIO_DIR / f"{sha}.opus"

        if not final_path.exists():
            final_path.write_bytes(opus_data)

        return sha, ""
    except Exception as exc:
        return None, str(exc)
    finally:
        tmp_opus.unlink(missing_ok=True)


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
