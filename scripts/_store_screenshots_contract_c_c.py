"""Part of _store_screenshots_contract_c.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path
from typing import Final, Iterable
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
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
from _store_screenshots_png import (
    EMPTY_DIGEST,
    pixel_digest,
    pixel_digest_bytes,
    png_size,
    read_proof,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_image_path,
    read_shot,
    sha256_of,
    entry_issues,
)
from _store_screenshots_contract_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_relpath,
    _scope_issues,
    slot_anchor,
)

def _pixels_digest_at(root: Path, ref: str, relpaths: Iterable[str]) -> str | None:
    """Pixel digest of the first present carrier at `ref`; None if absent."""
    for relpath in relpaths:
        data = git_show_bytes(root, ref, relpath)
        if data is not None:
            return pixel_digest_bytes(data)
    return None

def _verdict_base_digest(root: Path, verdict: dict, key: str) -> str:
    """Pixels of the frame at the verdict's base commit.

    Schema 2 verdicts carry the digest; normalized schema 1 verdicts leave
    it unresolved and the gate computes it from the base tree (task #2834).
    A frame absent at the base (a new frame) digests as empty bytes.
    """
    digest = verdict.get("basePixelDigest")
    if digest:
        return str(digest)
    relpath = frame_relpath(root, key)
    legacy = f"docs/ui-screenshots/images/{Path(relpath).name}"
    found = _pixels_digest_at(root, str(verdict["baseCommit"]), (relpath, legacy))
    return found if found is not None else EMPTY_DIGEST

def _base_pixels_moved(
    root: Path,
    base: str,
    verdict: dict,
    key: str,
    relpaths: Iterable[str] | None = None,
) -> bool:
    """Whether the base ref's pixels for this frame left the verdict behind.

    A restamp (new bytes, same pixels) is not a move: only a pixel-digest
    change against `basePixelDigest` kills the verdict.
    """
    if relpaths is None:
        relpath = frame_relpath(root, key)
        relpaths = (relpath, f"docs/ui-screenshots/images/{Path(relpath).name}")
    now = _pixels_digest_at(root, base, tuple(relpaths))
    if now is None:
        return False
    return now != _verdict_base_digest(root, verdict, key)

def _changed_slot_issues(
    root: Path,
    base: str,
    slot: dict,
    current_entry: dict | None,
    ctx: dict,
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    verdict = ctx["proof"]["frames"][key]
    relpaths = (
        f"{STORE_DIR}/{slot['file']}",
        frame_relpath(root, key),
        f"docs/ui-screenshots/images/{Path(frame_relpath(root, key)).name}",
    )
    if _base_pixels_moved(root, base, verdict, key, relpaths):
        return [
            f"base moved for changed frame {key}: merge the base into the branch, "
            "or recapture with --base"
        ]
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return [f"slot {slot_id}: changed frame is absent"]
    issues: list[str] = []
    if pixel_digest(target) != verdict["pixelDigest"]:
        issues.append(f"slot {slot_id}: frame differs from the proof pixelDigest")
    image = frame_image_path(root, key)
    if image is None or image.read_bytes() != target.read_bytes():
        issues.append(f"slot {slot_id}: store frame differs from the tracked image")
    stamp = read_proof(target)
    if stamp is None or stamp.get("commit") != verdict["captureCommit"]:
        issues.append(f"slot {slot_id}: frame stamp is not from the proof capture")
    shot = read_shot(root, key)
    if shot is None or shot.get("commit") != verdict["captureCommit"]:
        issues.append(
            f"slot {slot_id}: documentation frame is not from the proof capture"
        )
    if current_entry is None or current_entry.get("commit") != verdict["captureCommit"]:
        issues.append(f"slot {slot_id}: manifest entry is not from the proof capture")
    return issues
