"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Final, Iterable
from _store_screenshots_deletion import (
    CATALOG_RELPATH,
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
)
from _store_screenshots_deletion import (
    is_proof_path as _is_proof_path,
)
from _store_screenshots_git import (
    git,
)
from _store_screenshots_proof import read_proof_file
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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
from _store_screenshots_contract_i import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slot_issues,  # noqa: F401
    _unverified_slot_issues,  # noqa: F401
    _reference_moved_paths,  # noqa: F401
    _expand_spec,  # noqa: F401
)
from _store_screenshots_contract_k import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MANIFEST_DIR,  # noqa: F401
    fragment_relpath,  # noqa: F401
    base_manifest_entries,  # noqa: F401
    _is_carrier_path,  # noqa: F401
)
from _store_screenshots_contract_l import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FRAGMENT_FIELDS,  # noqa: F401
    manifest_fragment_paths,  # noqa: F401
    read_manifest_entries,  # noqa: F401
    manifest_issues,  # noqa: F401
)

SCHEMA: Final[int] = 1


def load_catalog(root: Path) -> dict:
    """Read the slot catalog and refuse a foreign schema."""
    catalog = read_json(root / CATALOG_RELPATH)
    if catalog.get("schema") != SCHEMA:
        raise ValueError(
            f"catalog schema is {catalog.get('schema')!r}, this script speaks {SCHEMA!r}"
        )
    return catalog


def proof_issues(
    root: Path,
    base: str,
    changed: Iterable[str],
    deleted: Iterable[str] = (),
) -> list[str]:
    """Apply the four-register PR gate to the proof and the carrier files.

    A UI change needs a full proof; a carrier change without UI needs a proof
    of its changed slots; a registry-only or tool-only PR needs none. A proof
    attests which frames changed — verdicts are checked against the committed
    files, never against capture directories outside the repository.
    """
    paths = [path.replace("\\", "/") for path in changed]
    removed = [path.replace("\\", "/") for path in deleted]
    issues = _deletion_issues(root, removed)
    ui_changed = any(is_ui_change(path) for path in paths)
    carrier = {path for path in paths if _is_carrier_path(path)}
    catalog_changed = CATALOG_RELPATH in paths
    # A deleted proof is cleanup, not the proof of this PR.
    proof_paths = [
        path for path in paths if _is_proof_path(path) and path not in removed
    ]
    if not (ui_changed or carrier or catalog_changed or proof_paths):
        # Registry-only or tool-only PR: no proof, no carrier to compare.
        return issues

    if len(proof_paths) != 1:
        issues.append(
            "UI or store carrier changed without exactly one proof file "
            f"(found {len(proof_paths)})"
        )
        return issues

    proof = read_proof_file(root / proof_paths[0])
    if proof is None:
        raise ValueError(f"proof is absent: {proof_paths[0]}")
    touch_issues = _schema1_touch_issues(root, base, proof, proof_paths[0])
    if touch_issues:
        return sorted(set(issues + touch_issues))
    slots = load_catalog(root)["slots"]
    issues.extend(_scope_issues(proof, ui_changed, slots))

    base_commit = git(root, "rev-parse", "--verify", base)
    moved = _reference_moved_paths(root, base, proof, base_commit)
    base_entries = base_manifest_entries(root, base)
    current_entries = read_manifest_entries(root)
    ctx = {"proof": proof, "base_entries": base_entries, "moved": moved}
    for slot in slots:
        issues.extend(
            _slot_issues(root, base, slot, current_entries.get(str(slot["id"])), ctx)
        )
    slotted = {str(slot["frame"]) for slot in slots}
    for key, verdict in proof["frames"].items():
        if key not in slotted:
            issues.extend(_slotless_frame_issues(root, base, proof, key, verdict))
    return sorted(set(issues))
