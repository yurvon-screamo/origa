"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
    STORE_DIR,
)
from _store_screenshots_png import (
    pixel_digest,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    frame_image_path,  # noqa: F401
    read_shot,  # noqa: F401
    sha256_of,  # noqa: F401
    entry_issues,  # noqa: F401
)
from _store_screenshots_contract_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    frame_relpath,  # noqa: F401
    _scope_issues,  # noqa: F401
    slot_anchor,  # noqa: F401
)
from _store_screenshots_contract_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    read_json,  # noqa: F401
    _pixels_digest_at,  # noqa: F401
    _verdict_base_digest,  # noqa: F401
    _base_pixels_moved,  # noqa: F401
    _changed_slot_issues,  # noqa: F401
)
from _store_screenshots_contract_d_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _master_restamped,  # noqa: F401
    _same_as_base,  # noqa: F401
    _carrier_files,  # noqa: F401
)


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
