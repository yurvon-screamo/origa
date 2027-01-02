"""Verdict checks for frames behind no catalog slot.

Registry frames without a slot still bind their files: a changed
verdict must match the proof capture, an unchanged verdict must
still match the base (with the master-restamp pixel tolerance). The
slotted counterparts live in _store_screenshots_slot_checks.
"""

from __future__ import annotations

from pathlib import Path

from _store_screenshots_base_movement import (
    _base_pixels_moved,
    _master_restamped,
    _same_as_base,
)
from _store_screenshots_frames import frame_image_path, read_shot
from _store_screenshots_png import pixel_digest
from _store_screenshots_slot_checks import _frame_carriers


def _slotless_changed_issues(
    root: Path, base: str, key: str, verdict: dict
) -> list[str]:
    if _base_pixels_moved(root, base, verdict, key):
        return [
            f"base moved for changed frame {key}: merge the base into the "
            "branch, or recapture with --base"
        ]
    issues: list[str] = []
    image = frame_image_path(root, key)
    if image is None or not image.is_file():
        issues.append(f"frame {key}: changed frame is absent")
    elif pixel_digest(image) != verdict["pixelDigest"]:
        issues.append(f"frame {key}: frame differs from the proof pixelDigest")
    shot = read_shot(root, key)
    if shot is None or shot.get("commit") != verdict["captureCommit"]:
        issues.append(f"frame {key}: documentation frame is not from the proof capture")
    return issues


def _slotless_unchanged_issues(
    root: Path, base: str, key: str, verdict: dict
) -> list[str]:
    issues: list[str] = []
    pixels_moved = _base_pixels_moved(root, base, verdict, key)
    for relpath, current in _frame_carriers(root, key).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if pixels_moved:
            message = (
                f"base moved for frame {key}: merge the base into the branch, "
                "no recapture needed"
            )
            if message not in issues:
                issues.append(message)
            continue
        if (
            current.is_file()
            and pixel_digest(current) == verdict["pixelDigest"]
            and _master_restamped(root, base, verdict, relpath)
        ):
            continue
        issues.append(f"frame {key}: {relpath} differs from {base}")
    return issues


def _slotless_frame_issues(
    root: Path, base: str, proof: dict, key: str, verdict: dict
) -> list[str]:
    """Verdicts for registry frames behind no catalog slot still bind files."""
    if verdict["changed"]:
        return _slotless_changed_issues(root, base, key, verdict)
    return _slotless_unchanged_issues(root, base, key, verdict)
