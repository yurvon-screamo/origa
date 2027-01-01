"""Part of _store_screenshots_contract_a.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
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
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_a_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_image_path,
    read_shot,
    sha256_of,
)

def entry_issues(root: Path, slot_id: str, slot: dict, entry: dict) -> list[str]:
    """Check one manifest row against its catalog slot and documentation frame."""
    issues: list[str] = []
    if entry.get("frame") != slot["frame"]:
        issues.append(f"slot {slot_id}: manifest frame drifted from the catalog")
    if entry.get("channel") != slot["channel"]:
        issues.append(f"slot {slot_id}: manifest channel drifted from the catalog")
    # Squash and rebase merges are enabled in this repository, so a capture
    # commit need not be reachable from HEAD. Freshness is proved by the PR
    # proof and its verdicts, not by ancestry.
    commit = str(entry.get("commit", ""))
    if len(commit) != 40 or any(char not in "0123456789abcdef" for char in commit):
        issues.append(f"slot {slot_id}: malformed capture commit")
    if not entry.get("capturedAt"):
        issues.append(f"slot {slot_id}: no capture time in the manifest")

    frame_key = str(slot["frame"])
    shot = read_shot(root, frame_key)
    if shot is None:
        return issues + [f"slot {slot_id}: no documentation frame {frame_key}"]
    if shot.get("commit") and commit != shot["commit"]:
        issues.append(
            f"slot {slot_id}: capture commit differs from the documentation frame stamp"
        )
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return issues + [f"slot {slot_id}: frame file is absent: {slot['file']}"]

    digest = sha256_of(target)
    if digest != entry["sha256"]:
        issues.append(f"slot {slot_id}: frame sha256 differs from the manifest")
    if entry.get("bytes") != target.stat().st_size:
        issues.append(f"slot {slot_id}: frame size in bytes differs from the file")
    if digest != shot["sha256"]:
        issues.append(f"slot {slot_id}: frame drifted from the documentation frame")
    if png_size(target) != (shot["width"], shot["height"]):
        issues.append(f"slot {slot_id}: frame size differs from the shot")

    proof = read_proof(target)
    if proof is None:
        if entry.get("proof") != "registry-only":
            issues.append(f"slot {slot_id}: undecided proof status")
    elif entry.get("proof") != "stamped":
        issues.append(f"slot {slot_id}: proof stamp not declared in the manifest")
    elif proof["commit"] != commit or proof["screen"] != shot.get("screen"):
        issues.append(f"slot {slot_id}: proof stamp disagrees with the provenance")
    return issues
