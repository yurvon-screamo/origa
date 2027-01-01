"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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
from _store_screenshots_contract_i_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slot_issues,  # noqa: F401
    _unverified_slot_issues,  # noqa: F401
    _reference_moved_paths,  # noqa: F401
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
