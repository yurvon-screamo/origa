"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import urllib.request
from pathlib import Path

EXAMPLES_URL = "https://www.edrdg.org/pub/Nihongo/examples.utf.gz"


def ensure_examples_file(path: Path) -> None:
    """Fetch the corpus into `path.parent` unless a fresh copy exists."""
    if path.exists() and path.stat().st_size > 1_000_000:
        return
    import gzip

    gz = (
        path.parent / "examples.utf.gz"
    )  # was WORK/... (main-set global in build_examples)
    if not gz.exists():
        print(f"downloading {EXAMPLES_URL} ...", flush=True)
        req = urllib.request.Request(
            EXAMPLES_URL, headers={"User-Agent": "origa-build"}
        )
        with urllib.request.urlopen(req, timeout=60) as resp, gz.open("wb") as dst:
            while chunk := resp.read(1 << 20):
                dst.write(chunk)
    with (
        gzip.open(gz, "rt", encoding="utf-8") as src,
        path.open("w", encoding="utf-8") as dst,
    ):
        while chunk := src.read(1 << 20):
            dst.write(chunk)
