"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
from pathlib import Path
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
    PROOFS_DIR,
)
from _store_screenshots_proof import read_proof_file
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
from _store_screenshots_contract_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,  # noqa: F401
    _descriptor_block,  # noqa: F401
    _resolve_candidates,  # noqa: F401
)
from _store_screenshots_contract_f_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,  # noqa: F401
    EXPECTED_STORES,  # noqa: F401
    write_json,  # noqa: F401
    known_channels,  # noqa: F401
    catalog_slots,  # noqa: F401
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
