"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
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

from _store_screenshots_contract_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_image_path,
    read_shot,
    sha256_of,
    entry_issues,
)
from _store_screenshots_contract_b_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_relpath,
    _scope_issues,
)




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
