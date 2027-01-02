"""The PR proof gate: verdicts checked against the committed carrier.

A UI change needs a full proof; a carrier change without UI needs a
proof of its changed slots; a registry-only or tool-only PR needs
none. Verdicts are checked against pixels and stamps in the tree —
a frame whose base pixels moved, whose stamp is not from the proof
capture, or whose manifest entry drifted is red. Deleted carriers
are guarded by _store_screenshots_deletion.
"""

from __future__ import annotations

import subprocess
from pathlib import Path
from typing import Iterable

from _store_screenshots_base_movement import (
    _base_moved_paths,
)
from _store_screenshots_slotless_checks import _slotless_frame_issues
from _store_screenshots_slot_checks import (
    _slot_issues,
    _scope_issues,
)
from _store_screenshots_catalog import load_catalog
from _store_screenshots_deletion import (
    CATALOG_RELPATH,
    MANIFEST_RELPATH,
    PROOFS_DIR,
    STORE_DIR,
    STORE_README_RELPATH,
    deletion_issues,
)
from _store_screenshots_deletion import is_proof_path as _is_proof_path
from _store_screenshots_frames import is_ui_change
from _store_screenshots_git import git, git_show_bytes
from _store_screenshots_manifest import (
    MANIFEST_DIR,
    base_manifest_entries,
    read_manifest_entries,
)
from _store_screenshots_proof import read_proof_file


def _is_carrier_path(path: str) -> bool:
    """A path that holds frame bytes or a manifest fragment, not docs."""
    if path.startswith(f"{PROOFS_DIR}/") or path in (
        CATALOG_RELPATH,
        STORE_README_RELPATH,
    ):
        return False
    return path.startswith(f"{STORE_DIR}/") and (
        path.endswith(".png")
        or path == MANIFEST_RELPATH
        or (path.startswith(f"{MANIFEST_DIR}/") and path.endswith(".json"))
    )


def _deletion_issues(root: Path, removed: Iterable[str]) -> list[str]:
    """Guard frame deletions via _store_screenshots_deletion (uwuwu#2863)."""
    return deletion_issues(root, removed)


def _schema1_touch_issues(
    root: Path, base: str, proof: dict, proof_path: str
) -> list[str]:
    """Transition rule (task #2834 slice 1): a schema 1 proof is an anchor
    only while untouched; a PR that touches its proof must bring schema 2,
    so the global-proof conflict class cannot ride in on an old-branch
    proof file."""
    if proof.get("sourceSchema") != 1:
        return []
    current_bytes = (root / proof_path).read_bytes()
    if git_show_bytes(root, base, proof_path) == current_bytes:
        return []
    return [
        f"proof {proof_path} is schema 1 and changed — "
        "recapture so the proof is written as schema 2"
    ]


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
