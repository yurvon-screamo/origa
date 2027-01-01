"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import subprocess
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
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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
from _store_screenshots_contract_h import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    legacy_shas,
    _frame_paths,
    _base_moved_paths,
    _deletion_issues,
    _frame_carriers,
    _slotless_unchanged_issues,
    _slotless_frame_issues,
    _cached_text,
)
from _store_screenshots_contract_i_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _slot_issues,
    _unverified_slot_issues,
    _reference_moved_paths,
)





def _expand_spec(
    root: Path,
    ref: str,
    importer: str,
    spec: str,
    state: dict,
) -> None:
    """Push the first present resolution candidate of one import spec."""
    for target in _resolve_candidates(importer, spec):
        if target.endswith(".test.ts") or target in state["seen"]:
            continue
        if _cached_text(root, ref, target, state["cache"]) is not None:
            state["stack"].append(target)
            return
