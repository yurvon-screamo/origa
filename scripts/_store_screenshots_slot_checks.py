"""Per-slot verdict checks of the proof gate.

One catalog slot (or one slotless frame) against its proof verdict:
changed frames must match the proof capture exactly, unchanged frames
must still match the base (a master restamp with equal pixels is the
declared tolerance), and a changed slot without a verdict is a
finding. The gate that decides whether a proof is needed at all lives
in _store_screenshots_proof_gate.
"""

from __future__ import annotations

from pathlib import Path

from _store_screenshots_base_movement import (
    _base_pixels_moved,
    _master_restamped,
    _same_as_base,
)
from _store_screenshots_deletion import STORE_DIR
from _store_screenshots_frames import frame_image_path, frame_relpath, read_shot
from _store_screenshots_png import pixel_digest, read_proof


def _frame_paths(root: Path, key: str) -> set[str]:
    return {frame_relpath(root, key)}


def _carrier_files(root: Path, slot: dict) -> dict[str, Path]:
    """Every tracked carrier file of one catalog slot, keyed by relpath."""
    key = str(slot["frame"])
    image = frame_image_path(root, key)
    return {
        f"{STORE_DIR}/{slot['file']}": root / STORE_DIR / slot["file"],
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }


def _frame_carriers(root: Path, key: str) -> dict[str, Path]:
    """Documentation carriers of a frame that has no catalog slot."""
    image = frame_image_path(root, key)
    return {
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }


def _scope_issues(proof: dict, ui_changed: bool, slots: list[dict]) -> list[str]:
    issues: list[str] = []
    if ui_changed and proof["scope"] != "full":
        issues.append("a UI change needs scope=full")
    if not ui_changed and proof["scope"] not in ("full", "partial"):
        issues.append("a store-only change needs scope=full or partial")
    verdicts = list(proof["frames"].values())
    if any(verdict["captureCommit"] == verdict["baseCommit"] for verdict in verdicts):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    elif (
        not verdicts
        and proof.get("captureCommit")
        and proof.get("captureCommit") == proof.get("baseCommit")
    ):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    if proof["scope"] == "full":
        for slot in slots:
            if str(slot["frame"]) not in proof["frames"]:
                issues.append(f"proof has no verdict for frame {slot['frame']}")
    return issues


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


def _unchanged_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    key = str(slot["frame"])
    slot_id = str(slot["id"])
    base_entries = ctx["base_entries"]
    verdict = ctx["proof"]["frames"][key]
    relpaths = (
        f"{STORE_DIR}/{slot['file']}",
        frame_relpath(root, key),
        f"docs/ui-screenshots/images/{Path(frame_relpath(root, key)).name}",
    )
    pixels_moved = _base_pixels_moved(root, base, verdict, key, relpaths)
    issues: list[str] = []
    moved_reported = False
    for relpath, current in _carrier_files(root, slot).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if (
            current.is_file()
            and pixel_digest(current) == verdict["pixelDigest"]
            and not pixels_moved
            and _master_restamped(root, base, verdict, relpath)
        ):
            # Master restamped this carrier: bytes moved there, pixels did not.
            continue
        if pixels_moved:
            if not moved_reported:
                issues.append(
                    f"base moved for frame {key}: merge the base into the branch, "
                    "no recapture needed"
                )
                moved_reported = True
        else:
            issues.append(f"slot {slot_id}: {relpath} differs from {base}")
    if current_entry is None or current_entry != base_entries.get(slot_id):
        issues.append(f"slot {slot_id}: unchanged manifest entry differs from {base}")
    return issues


def _slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    verdict = ctx["proof"]["frames"].get(str(slot["frame"]))
    if verdict is None:
        return _unverified_slot_issues(root, base, slot, current_entry, ctx)
    if verdict["changed"]:
        return _changed_slot_issues(root, base, slot, current_entry, ctx)
    return _unchanged_slot_issues(root, base, slot, current_entry, ctx)


def _unverified_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    """A partial proof must still cover every slot the PR actually changed."""
    slot_id = str(slot["id"])
    key = str(slot["frame"])
    files = _carrier_files(root, slot)
    changed = any(
        not _same_as_base(root, base, relpath, current)
        for relpath, current in files.items()
    ) or current_entry != ctx["base_entries"].get(slot_id)
    if not changed:
        return []
    frame_files = _frame_paths(root, key) | {f"{STORE_DIR}/{slot['file']}"}
    if ctx["moved"] & frame_files:
        return [
            f"base moved for frame {key}: merge the base into the branch, "
            "no recapture needed"
        ]
    return [f"slot {slot_id}: changed without a verdict in the proof"]
