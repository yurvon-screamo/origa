"""Part of _store_screenshots_contract_a.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import hashlib
from pathlib import Path
from _store_screenshots_deletion import (
    CATALOG_RELPATH,
    FEATURES_RELPATH,
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
    MANIFEST_RELPATH,
    PROOFS_DIR,
    STORE_DIR,
    STORE_README_RELPATH,
    deletion_issues,
)
from _store_screenshots_png import (
    EMPTY_DIGEST,
    pixel_digest,
    pixel_digest_bytes,
    png_size,
    read_proof,
)

def frame_image_path(root: Path, key: str) -> Path | None:
    """The documentation PNG of a frame key, wherever its feature folder is."""
    matches = sorted((root / FEATURES_RELPATH).glob(f"*/screenshots/{key}.png"))
    return matches[0] if matches else None

def read_shot(root: Path, key: str) -> dict | None:
    """The shot facts of a documentation frame, derived from its PNG bytes.

    Replaces the demolished JSON registry (uwuwu#1844): sha256 and size from
    the bytes, commit/screen from the proof stamp when present.
    """
    image = frame_image_path(root, key)
    if image is None:
        return None
    width, height = png_size(image)
    proof = read_proof(image)
    parts = key.split("--")
    screen = proof["screen"] if proof else "--".join(parts[1:-2])
    return {
        "sha256": sha256_of(image),
        "width": width,
        "height": height,
        "commit": proof["commit"] if proof else "",
        "screen": screen,
        "capturedAt": "",
    }

def sha256_of(path: Path) -> str:
    """SHA256 of a file, streamed."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()
