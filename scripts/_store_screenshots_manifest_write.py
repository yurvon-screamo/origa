"""Writing store frames and their manifest rows/fragments.

One writer for both prepare paths (plain and proof): a frame lands at
its catalog path, its row is built from the written file, and the
fragment set is made to match the catalog exactly.
"""

from __future__ import annotations

from pathlib import Path
from typing import Sequence

from _store_screenshots_deletion import MANIFEST_RELPATH, STORE_DIR
from _store_screenshots_manifest import (
    fragment_relpath,
    manifest_fragment_paths,
    sha256_of,
    write_json,
)
from _store_screenshots_png import png_size, read_proof


def manifest_record(root: Path, slot: dict, facts: dict) -> dict:
    """Manifest row of a frame written from a source path."""
    target = root / STORE_DIR / slot["file"]
    width, height = png_size(target)
    stamp = read_proof(target)
    return {
        "id": slot["id"],
        "store": slot["store"],
        "file": slot["file"],
        "sha256": sha256_of(target),
        "bytes": target.stat().st_size,
        "width": width,
        "height": height,
        "frame": facts["key"],
        "viewport": slot["viewport"],
        "locale": slot["locale"],
        "channel": slot["channel"],
        "proof": "stamped" if stamp is not None else "registry-only",
        "capturedAt": facts["capturedAt"],
        "commit": facts["commit"],
    }


def write_manifest_fragments(root: Path, records: Sequence[dict]) -> None:
    """Write one fragment per slot and drop the legacy single manifest.

    Fragments with no record (a retired slot) are removed so `validate`
    sees exactly the catalog; the legacy ``manifest.json`` is unlinked —
    `prepare` never writes it again (task #2834).
    """
    expected = {fragment_relpath(str(record["id"])) for record in records}
    for record in records:
        write_json(root / fragment_relpath(str(record["id"])), record)
    for path in manifest_fragment_paths(root).values():
        relpath = path.relative_to(root).as_posix()
        if relpath not in expected:
            path.unlink()
    legacy = root / MANIFEST_RELPATH
    if legacy.is_file():
        legacy.unlink()


def write_frame(root: Path, slot: dict, data: bytes) -> Path:
    """Write one catalog slot, creating its store folder when needed."""
    target = root / STORE_DIR / slot["file"]
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    return target
