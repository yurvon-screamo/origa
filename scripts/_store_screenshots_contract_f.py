"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
import re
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
from _store_screenshots_proof import read_proof_file, verdict_anchor_key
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
from _store_screenshots_contract_e import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,
    _descriptor_block,
    _resolve_candidates,
)
from _store_screenshots_contract_f_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,
    EXPECTED_STORES,
    write_json,
    known_channels,
    catalog_slots,
)







def preset_id(text: str | None, scenario: str) -> str | None:
    """Preset id declared for a scenario in the descriptors text, if any.

    Accepts both the hand-written shape (`preset: "x"`) and the generated
    projection (`"preset": "x"`, uwuwu#1844).
    """
    if text is None:
        return None
    block = _descriptor_block(text, scenario)
    if block is None:
        return None
    match = re.search(r"""["']?preset["']?\s*:\s*["']([^"']+)["']""", block)
    return match.group(1) if match else None

def _proof_records(root: Path) -> list[tuple[str, dict]]:
    """Committed proofs as (relpath, payload); a damaged proof is loud."""
    directory = root / PROOFS_DIR
    if not directory.is_dir():
        return []
    records: list[tuple[str, dict]] = []
    for path in sorted(directory.glob("*.json")):
        proof = read_proof_file(path)
        if proof is not None:
            records.append((f"{PROOFS_DIR}/{path.name}", proof))
    return records
