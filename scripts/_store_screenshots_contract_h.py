"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Iterable
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
    deletion_issues,
)
from _store_screenshots_git import (
    git_show_text,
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
from _store_screenshots_contract_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _master_restamped,  # noqa: F401
    _same_as_base,  # noqa: F401
    _carrier_files,  # noqa: F401
    _unchanged_slot_issues,  # noqa: F401
)
from _store_screenshots_contract_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,  # noqa: F401
    _descriptor_block,  # noqa: F401
    _resolve_candidates,  # noqa: F401
)
from _store_screenshots_contract_f import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,  # noqa: F401
    EXPECTED_STORES,  # noqa: F401
    write_json,  # noqa: F401
    known_channels,  # noqa: F401
    catalog_slots,  # noqa: F401
    preset_id,  # noqa: F401
    _proof_records,  # noqa: F401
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
from _store_screenshots_contract_h_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    legacy_shas,  # noqa: F401
    _base_moved_paths,  # noqa: F401
    _frame_carriers,  # noqa: F401
    _slotless_unchanged_issues,  # noqa: F401
    _slotless_frame_issues,  # noqa: F401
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
