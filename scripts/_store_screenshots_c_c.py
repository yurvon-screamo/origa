"""Part of _store_screenshots_c.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import subprocess
from pathlib import Path
from _store_screenshots_contract import (
    MANIFEST_RELPATH,
    PROOFS_DIR,
    STORE_DIR,
    base_manifest_entries,
    fragment_relpath,
    frame_image_path,
    manifest_fragment_paths,
    read_shot,
    load_catalog,
    png_size,
    proof_issues,
    read_json,
    read_manifest_entries,
    reproducibility_issues,
    sha256_of,
    validate,
    write_json,
)
from _store_screenshots_git import git_show_bytes, head_commit

def gate_issues(root: Path, base: str) -> list[str]:
    """Per-slot carrier consistency against the base (task #2834).

    A slot's fragment and its store frame move together: comparing entry
    dicts and frame bytes per slot (not paths globally) keeps the PR1
    migration itself green — base entries read from the legacy manifest
    equal the fragments written from them.
    """
    issues: list[str] = []
    current = read_manifest_entries(root)
    base_entries = base_manifest_entries(root, base)
    for slot in load_catalog(root)["slots"]:
        slot_id = str(slot["id"])
        fragment_changed = current.get(slot_id) != base_entries.get(slot_id)
        base_bytes = git_show_bytes(root, base, f"{STORE_DIR}/{slot['file']}")
        target = root / STORE_DIR / slot["file"]
        frame_changed = (base_bytes is None) != (not target.is_file()) or (
            base_bytes is not None
            and target.is_file()
            and target.read_bytes() != base_bytes
        )
        if fragment_changed and not frame_changed:
            issues.append(
                f"slot {slot_id}: manifest fragment changed without a refreshed frame"
            )
        if frame_changed and not fragment_changed:
            issues.append(
                f"slot {slot_id}: store frame changed without a refreshed fragment"
            )
    return issues

def changed_since(root: Path, base: str) -> list[str]:
    """Files of the merge-base range, so a shared ancestor is handled."""
    result = subprocess.run(
        ["git", "-C", str(root), "diff", "--name-only", f"{base}...HEAD"],
        capture_output=True,
        text=True,
        check=True,
    )
    return [line for line in result.stdout.splitlines() if line]

def deleted_since(root: Path, base: str) -> list[str]:
    """Paths removed in the PR range, so a silent frame loss is loud."""
    result = subprocess.run(
        [
            "git",
            "-C",
            str(root),
            "diff",
            "--name-only",
            "--diff-filter=D",
            f"{base}...HEAD",
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    return [line for line in result.stdout.splitlines() if line]

def check(root: Path, base: str) -> list[str]:
    """Validate the carrier and apply the PR gate to the change set."""
    changed = changed_since(root, base)
    deleted = deleted_since(root, base)
    return (
        validate(root)
        + gate_issues(root, base)
        + proof_issues(root, base, changed, deleted)
        + reproducibility_issues(root)
    )
