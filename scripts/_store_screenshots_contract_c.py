"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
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
from _store_screenshots_contract_c_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _pixels_digest_at,  # noqa: F401
    _verdict_base_digest,  # noqa: F401
    _base_pixels_moved,  # noqa: F401
    _changed_slot_issues,  # noqa: F401
)


def read_json(path: Path) -> dict:
    """Read a JSON object; an unreadable contract is a loud failure."""
    return json.loads(path.read_text(encoding="utf-8"))
