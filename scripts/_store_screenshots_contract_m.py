"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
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
from _store_screenshots_deletion import (
    is_proof_path as _is_proof_path,
)
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
from _store_screenshots_proof import read_proof_file, verdict_anchor_key
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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
from _store_screenshots_contract_g import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    UI_ROOT,
    NON_VISUAL,
    is_ui_change,
    is_visual_input,
    fragment_slot_id,
    _diff_paths,
    _schema1_touch_issues,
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
from _store_screenshots_contract_i import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _slot_issues,
    _unverified_slot_issues,
    _reference_moved_paths,
    _expand_spec,
)
from _store_screenshots_contract_k import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    MANIFEST_DIR,
    fragment_relpath,
    base_manifest_entries,
    _is_carrier_path,
)
from _store_screenshots_contract_l import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    FRAGMENT_FIELDS,
    manifest_fragment_paths,
    read_manifest_entries,
    manifest_issues,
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
