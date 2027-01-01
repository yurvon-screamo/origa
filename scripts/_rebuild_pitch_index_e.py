"""Part of rebuild_pitch_index.py, extracted without behavior change (uwuwu#3493)."""

import subprocess
import sys
from pathlib import Path
from _cdn_corpus import corpus_dir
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

FURIGANA_PATH = corpus_dir() / "dictionaries" / "JmdictFurigana.txt"

NHK_MEDIA = ROOT / "tmp" / "nhk_extract" / "nhk16" / "media"

DAIJISEN_MEDIA = ROOT / "tmp" / "daijisen_extract" / "daijisen" / "media"

MEDIA_DIRS: dict[str, Path] = {
    "nhk16": NHK_MEDIA,
    "daijisen": DAIJISEN_MEDIA,
}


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


def resolve_mp3_path(source: str, db_file: str) -> Path | None:
    """Convert DB file reference to actual filesystem path."""
    media_dir = MEDIA_DIRS.get(source)
    if not media_dir:
        return None
    filename = db_file.removeprefix("media/")
    full_path = media_dir / filename
    return full_path if full_path.exists() else None
