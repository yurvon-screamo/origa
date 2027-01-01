"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import hashlib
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

from _store_screenshots_contract_a_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_image_path,
    read_shot,
    sha256_of,
)
from _store_screenshots_contract_a_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    entry_issues,
)






