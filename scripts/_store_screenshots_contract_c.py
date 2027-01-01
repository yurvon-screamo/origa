"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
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
from _store_screenshots_contract_c_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _pixels_digest_at,
    _verdict_base_digest,
    _base_pixels_moved,
    _changed_slot_issues,
)


def read_json(path: Path) -> dict:
    """Read a JSON object; an unreadable contract is a loud failure."""
    return json.loads(path.read_text(encoding="utf-8"))




