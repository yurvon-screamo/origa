"""Reproducibility from HEAD: did a slot's capture inputs move?

A slot is reproducible when neither its capture inputs (scenario,
preset, shared harness closure) nor a visual core/UI input changed
between its anchor tree and HEAD. The anchor is the latest committed
proof verdict for the frame, falling back to the manifest commit.
Diff-only PR gates miss a slot captured from code that later changed
on master; this check compares anchor trees with HEAD directly.
"""

from __future__ import annotations

from pathlib import Path

from _store_screenshots_catalog import load_catalog
from _store_screenshots_deletion import PROOFS_DIR
from _store_screenshots_frames import is_visual_input
from _store_screenshots_git import (
    diff_paths_between,
    object_present,
)
from _store_screenshots_manifest import read_manifest_entries
from _store_screenshots_descriptor import END2END_CATALOG, preset_id
from _store_screenshots_import_closure import (
    _cached_text,
    _import_closure,
    _slot_starts,
)
from _store_screenshots_proof import read_proof_file, verdict_anchor_key


# --- Reproducibility from HEAD (task #2306) ---------------------------------
# A slot is reproducible when neither its capture inputs nor a visual core/UI
# input changed between its anchor tree and HEAD. The anchor is the latest
# committed proof verdict for the frame, falling back to the manifest commit.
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


def slot_anchor(
    root: Path, frame: str, manifest_commit: str, proofs: list[tuple[str, dict]]
) -> str | None:
    """Effective anchor: first candidate present in this checkout.

    Proof candidates order totally by capturedAt desc, captureCommit desc,
    then proof path desc; the manifest commit is the last fallback. Absent
    proof candidates are skipped silently; None means no anchor at all.
    """
    candidates = []
    for relpath, proof in proofs:
        verdict = proof["frames"].get(frame)
        if verdict is None:
            continue
        # Normalized proofs carry both facts per verdict; the top-level
        # fallback keeps a raw legacy shape readable.
        candidates.append(verdict_anchor_key(verdict, proof, relpath))
    candidates.sort(reverse=True)
    ordered = [commit for _, commit, _ in candidates]
    if manifest_commit:
        ordered.append(manifest_commit)
    for commit in ordered:
        if object_present(root, commit):
            return commit
    return None


def _slot_touched_inputs(
    root: Path,
    scenario: str,
    anchor: str,
    caches: dict,
) -> list[str]:
    """Changed paths since the anchor that are inputs of this scenario.

    The preset is read on HEAD and on the anchor; inputs are the union.
    `caches` carries the text/closure/diff memo dicts across slots.
    """
    inputs: set[str] = set()
    for ref in ("HEAD", anchor):
        preset = preset_id(
            _cached_text(root, ref, END2END_CATALOG, caches["text"]), scenario
        )
        starts = _slot_starts(scenario, preset)
        key = (ref, tuple(sorted(starts)))
        if key not in caches["closure"]:
            caches["closure"][key] = _import_closure(root, ref, starts, caches["text"])
        inputs |= caches["closure"][key]
    if anchor not in caches["diff"]:
        caches["diff"][anchor] = diff_paths_between(root, anchor)
    return sorted(
        path
        for path in caches["diff"][anchor]
        if path in inputs or is_visual_input(path)
    )


def reproducibility_issues(root: Path) -> list[str]:
    """Red per slot whose capture inputs changed since its anchor tree.

    Diff-only PR gates miss a slot captured from code that later changed on
    master; this check compares the anchor tree with HEAD directly, so it
    fires even when the PR diff never touched the slot. Unreachable anchors
    alone are not a finding — only changed inputs are.
    """
    entries = read_manifest_entries(root)
    if not entries:
        return []
    proofs = _proof_records(root)
    caches: dict = {"text": {}, "closure": {}, "diff": {}}
    issues: list[str] = []
    for slot in load_catalog(root)["slots"]:
        slot_id = str(slot["id"])
        frame = str(slot["frame"])
        scenario = frame.split("--", 1)[0]
        entry = entries.get(slot_id)
        manifest_commit = str(entry.get("commit", "")) if entry else ""
        anchor = slot_anchor(root, frame, manifest_commit, proofs)
        if anchor is None:
            issues.append(
                f"slot {slot_id}: no anchor commit in this checkout - "
                "recapture the slot"
            )
            continue
        touched = _slot_touched_inputs(root, scenario, anchor, caches)
        if touched:
            shown = ", ".join(touched[:5])
            extra = f" (+{len(touched) - 5} more)" if len(touched) > 5 else ""
            issues.append(
                f"slot {slot_id}: not reproducible from {anchor[:8]} - "
                f"capture inputs changed: {shown}{extra}"
            )
    return sorted(set(issues))
