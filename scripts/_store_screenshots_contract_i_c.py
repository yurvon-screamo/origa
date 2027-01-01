"""Part of _store_screenshots_contract_i.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import subprocess
from pathlib import Path
from _store_screenshots_deletion import (
    INVENTORY_RELPATH,  # noqa: F401 - re-exported for consumers and tests
    STORE_DIR,
)
from _store_screenshots_git import (
    git,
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


def _slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    verdict = ctx["proof"]["frames"].get(str(slot["frame"]))
    if verdict is None:
        return _unverified_slot_issues(root, base, slot, current_entry, ctx)
    if verdict["changed"]:
        return _changed_slot_issues(root, base, slot, current_entry, ctx)
    return _unchanged_slot_issues(root, base, slot, current_entry, ctx)


def _unverified_slot_issues(
    root: Path, base: str, slot: dict, current_entry: dict | None, ctx: dict
) -> list[str]:
    """A partial proof must still cover every slot the PR actually changed."""
    slot_id = str(slot["id"])
    key = str(slot["frame"])
    files = _carrier_files(root, slot)
    changed = any(
        not _same_as_base(root, base, relpath, current)
        for relpath, current in files.items()
    ) or current_entry != ctx["base_entries"].get(slot_id)
    if not changed:
        return []
    frame_files = _frame_paths(root, key) | {f"{STORE_DIR}/{slot['file']}"}
    if ctx["moved"] & frame_files:
        return [
            f"base moved for frame {key}: merge the base into the branch, "
            "no recapture needed"
        ]
    return [f"slot {slot_id}: changed without a verdict in the proof"]


def _reference_moved_paths(
    root: Path, base: str, proof: dict, base_commit: str
) -> set[str]:
    """Validate verdict base commits; path-moved set for unverified slots.

    The reference base is the smallest baseCommit string (lexicographic,
    not chronological — both branches of an unverified finding are red);
    verified slots judge per-frame pixel digests instead.
    """
    verdicts = list(proof["frames"].values())
    legacy_base = proof.get("baseCommit")
    known_bases = {str(verdict["baseCommit"]) for verdict in verdicts}
    if legacy_base and not known_bases:
        known_bases = {str(legacy_base)}
    for known in sorted(known_bases):
        try:
            git(root, "cat-file", "-e", known + "^{commit}")
        except subprocess.CalledProcessError as error:
            raise ValueError(
                f"proof baseCommit is not in this checkout: {known}"
            ) from error
    if not known_bases:
        return set()
    reference_base = min(known_bases)
    if base_commit == reference_base:
        return set()
    return _base_moved_paths(root, {"baseCommit": reference_base}, base)
