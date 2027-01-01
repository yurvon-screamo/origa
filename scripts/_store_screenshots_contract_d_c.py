"""Part of _store_screenshots_contract_d.py, extracted without behavior change (uwuwu#3493)."""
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
from _store_screenshots_contract_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_relpath,
    _scope_issues,
    slot_anchor,
)

def _master_restamped(root: Path, base: str, verdict: dict, relpath: str) -> bool:
    """Whether master bytes moved between the verdict base and `base`.

    The unchanged-verdict tolerance applies only to this case: master
    restamped the carrier (new bytes, same pixels). A branch-side restamp
    of an unchanged frame stays a US-17 finding ("differs from base") —
    unless master restamped the same carrier too, which this fact cannot
    distinguish from the branch restamp alone (declared remainder;
    pixels are still verified against verdict and base). The case arises
    in CI not only after a binary conflict resolved to the branch: it
    also fires for any unchanged frame whose carrier master restamped
    between the verdict base and the current base, including a
    deliberately older verdict base such as the mobile-short verdicts of
    uwuwu#2649 (baseCommit `0dc9989b6b`, PR base `19acb3cb8c`; only a
    source-digest restamp, uwuwu#2835, between them).
    Firing is not permission: choosing an old verdict base to mask a
    branch restamp is the rejected two-step (uwuwu#2862); without a
    master byte move a branch restamp stays a US-17 finding.
    """
    candidates = [relpath]
    if relpath.startswith(FEATURES_RELPATH):
        candidates.append(f"docs/ui-screenshots/images/{Path(relpath).name}")
    for candidate in candidates:
        before = git_show_bytes(root, str(verdict["baseCommit"]), candidate)
        now = git_show_bytes(root, base, candidate)
        if before is not None and now is not None:
            return before != now
    return False

def _same_as_base(root: Path, base: str, relpath: str, current: Path) -> bool:
    before = git_show_bytes(root, base, relpath)
    if before is None and relpath.startswith(f"{FEATURES_RELPATH}/"):
        # Bases predating the documentation contour (uwuwu#1844) keep the
        # tracked frame at the legacy images path; a pure move is unchanged.
        before = git_show_bytes(
            root, base, f"docs/ui-screenshots/images/{Path(relpath).name}"
        )
    return before is not None and current.is_file() and current.read_bytes() == before

def _carrier_files(root: Path, slot: dict) -> dict[str, Path]:
    """Every tracked carrier file of one catalog slot, keyed by relpath."""
    key = str(slot["frame"])
    image = frame_image_path(root, key)
    return {
        f"{STORE_DIR}/{slot['file']}": root / STORE_DIR / slot["file"],
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }
