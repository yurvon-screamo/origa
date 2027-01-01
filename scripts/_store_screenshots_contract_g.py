"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path
from typing import Final, Iterable
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_g_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    UI_ROOT,
    NON_VISUAL,
    is_ui_change,
    is_visual_input,
    fragment_slot_id,
)







def _diff_paths(
    root: Path, revision_range: str, diff_filter: str | None = None
) -> list[str]:
    """Paths of a git diff, optionally filtered by status."""
    command = ["diff", "--name-only"]
    if diff_filter:
        command.append(diff_filter)
    command.append(revision_range)
    return [line for line in git(root, *command).splitlines() if line]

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
