"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import posixpath
import re
from pathlib import Path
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
from _store_screenshots_contract_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    read_json,
    _pixels_digest_at,
    _verdict_base_digest,
    _base_pixels_moved,
    _changed_slot_issues,
)
from _store_screenshots_contract_e_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _descriptor_block,
    _resolve_candidates,
)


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


