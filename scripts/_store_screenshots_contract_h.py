"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import subprocess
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
from _store_screenshots_contract_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    read_json,
    _pixels_digest_at,
    _verdict_base_digest,
    _base_pixels_moved,
    _changed_slot_issues,
)
from _store_screenshots_contract_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _master_restamped,
    _same_as_base,
    _carrier_files,
    _unchanged_slot_issues,
)
from _store_screenshots_contract_e import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,
    _descriptor_block,
    _resolve_candidates,
)
from _store_screenshots_contract_f import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,
    EXPECTED_STORES,
    write_json,
    known_channels,
    catalog_slots,
    preset_id,
    _proof_records,
)
from _store_screenshots_contract_g import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    UI_ROOT,
    NON_VISUAL,
    is_ui_change,
    is_visual_input,
    fragment_slot_id,
    _diff_paths,
    _schema1_touch_issues,
)
from _store_screenshots_contract_h_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    legacy_shas,
    _base_moved_paths,
    _frame_carriers,
    _slotless_unchanged_issues,
    _slotless_frame_issues,
)



def _frame_paths(root: Path, key: str) -> set[str]:
    return {frame_relpath(root, key)}


def _deletion_issues(root: Path, removed: Iterable[str]) -> list[str]:
    """Guard frame deletions via _store_screenshots_deletion (uwuwu#2863)."""
    return deletion_issues(root, removed)




def _cached_text(root: Path, ref: str, path: str, cache: dict) -> str | None:
    key = (ref, path)
    if key not in cache:
        cache[key] = git_show_text(root, ref, path)
    return cache[key]
