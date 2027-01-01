"""Part of _store_screenshots_contract_b.py, extracted without behavior change (uwuwu#3493)."""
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

def frame_relpath(root: Path, key: str) -> str:
    """Repo-relative path of a frame PNG (fallback under misc when absent)."""
    found = frame_image_path(root, key)
    if found is not None:
        return found.relative_to(root).as_posix()
    return f"{FEATURES_RELPATH}/misc/screenshots/{key}.png"

def _scope_issues(proof: dict, ui_changed: bool, slots: list[dict]) -> list[str]:
    issues: list[str] = []
    if ui_changed and proof["scope"] != "full":
        issues.append("a UI change needs scope=full")
    if not ui_changed and proof["scope"] not in ("full", "partial"):
        issues.append("a store-only change needs scope=full or partial")
    verdicts = list(proof["frames"].values())
    if any(verdict["captureCommit"] == verdict["baseCommit"] for verdict in verdicts):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    elif (
        not verdicts
        and proof.get("captureCommit")
        and proof.get("captureCommit") == proof.get("baseCommit")
    ):
        issues.append("proof captureCommit equals baseCommit — no new capture")
    if proof["scope"] == "full":
        for slot in slots:
            if str(slot["frame"]) not in proof["frames"]:
                issues.append(f"proof has no verdict for frame {slot['frame']}")
    return issues
