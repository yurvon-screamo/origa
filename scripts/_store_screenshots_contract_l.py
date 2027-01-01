"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Final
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
from _store_screenshots_contract_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    read_json,  # noqa: F401
    _pixels_digest_at,  # noqa: F401
    _verdict_base_digest,  # noqa: F401
    _base_pixels_moved,  # noqa: F401
    _changed_slot_issues,  # noqa: F401
)
from _store_screenshots_contract_g import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    UI_ROOT,  # noqa: F401
    NON_VISUAL,  # noqa: F401
    is_ui_change,  # noqa: F401
    is_visual_input,  # noqa: F401
    fragment_slot_id,  # noqa: F401
    _diff_paths,  # noqa: F401
    _schema1_touch_issues,  # noqa: F401
)
from _store_screenshots_contract_h import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    legacy_shas,  # noqa: F401
    _frame_paths,  # noqa: F401
    _base_moved_paths,  # noqa: F401
    _deletion_issues,  # noqa: F401
    _frame_carriers,  # noqa: F401
    _slotless_unchanged_issues,  # noqa: F401
    _slotless_frame_issues,  # noqa: F401
    _cached_text,  # noqa: F401
)
from _store_screenshots_contract_k import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MANIFEST_DIR,  # noqa: F401
    fragment_relpath,  # noqa: F401
    base_manifest_entries,  # noqa: F401
    _is_carrier_path,  # noqa: F401
)

FRAGMENT_FIELDS: Final[tuple[str, ...]] = (
    "id",
    "store",
    "file",
    "sha256",
    "bytes",
    "width",
    "height",
    "frame",
    "viewport",
    "locale",
    "channel",
    "proof",
    "capturedAt",
    "commit",
)


def manifest_fragment_paths(root: Path) -> dict[str, Path]:
    """Working-tree fragments keyed by the slot id their path names."""
    directory = root / MANIFEST_DIR
    if not directory.is_dir():
        return {}
    found: dict[str, Path] = {}
    for path in sorted(directory.glob("*/*.json")):
        found[fragment_slot_id(path.relative_to(root).as_posix())] = path
    return found


def read_manifest_entries(root: Path) -> dict[str, dict]:
    """Current manifest entries by slot id, from HEAD fragments only.

    The legacy single ``manifest.json`` in HEAD is no longer read here
    (PR1 of task #2834 deleted that carrier); `validate` flags its
    presence. The base reader below keeps the legacy fallback for bases
    predating PR1 — its removal condition is recorded in the task body.
    """
    entries: dict[str, dict] = {}
    for path in manifest_fragment_paths(root).values():
        entry = read_json(path)
        entries[str(entry.get("id"))] = entry
    return entries


def manifest_issues(
    root: Path, entries: dict[str, dict], slots: dict[str, dict]
) -> list[str]:
    """Check manifest fragments, orphan entries and legacy reuse."""
    issues: list[str] = []
    for slot_id, slot in slots.items():
        entry = entries.get(slot_id)
        if entry is None:
            issues.append(f"slot {slot_id}: no manifest fragment")
            continue
        if set(entry.keys()) != set(FRAGMENT_FIELDS):
            issues.append(
                f"slot {slot_id}: manifest fragment fields drifted "
                f"({sorted(entry.keys())} != {sorted(FRAGMENT_FIELDS)})"
            )
            continue
        issues.extend(entry_issues(root, slot_id, slot, entry))
    for slot_id in entries.keys() - slots.keys():
        issues.append(f"manifest entry {slot_id} has no catalog slot")

    legacy = legacy_shas(root)
    for entry in entries.values():
        if entry.get("sha256") in legacy:
            issues.append(
                f"entry {entry['id']}: a legacy CDN asset was reused as a frame"
            )
    return issues
