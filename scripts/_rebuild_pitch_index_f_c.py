"""Part of _rebuild_pitch_index_f.py, extracted without behavior change (uwuwu#3493)."""

import hashlib
import subprocess
import tempfile
from pathlib import Path
from _cdn_corpus import corpus_dir

AUDIO_DIR = corpus_dir() / "pitch" / "audio"

HASH_LEN = 16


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
