"""Part of _store_screenshots_contract_h.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import subprocess
from pathlib import Path
from _store_screenshots_git import (
    git,
)
from _store_screenshots_png import (
    pixel_digest,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    frame_image_path,  # noqa: F401
    read_shot,  # noqa: F401
    sha256_of,  # noqa: F401
    entry_issues,  # noqa: F401
)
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
from _store_screenshots_contract_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _master_restamped,  # noqa: F401
    _same_as_base,  # noqa: F401
    _carrier_files,  # noqa: F401
    _unchanged_slot_issues,  # noqa: F401
)
from _store_screenshots_contract_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,  # noqa: F401
    _descriptor_block,  # noqa: F401
    _resolve_candidates,  # noqa: F401
)
from _store_screenshots_contract_f import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,  # noqa: F401
    EXPECTED_STORES,  # noqa: F401
    write_json,  # noqa: F401
    known_channels,  # noqa: F401
    catalog_slots,  # noqa: F401
    preset_id,  # noqa: F401
    _proof_records,  # noqa: F401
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


def legacy_shas(root: Path) -> set[str]:
    """Hashes of published legacy assets — never reuse their pixels."""
    registry = read_json(root / STORE_ASSETS_RELPATH)
    return {str(asset["sha256"]) for asset in registry["assets"]}


def _base_moved_paths(root: Path, proof: dict, base: str) -> set[str]:
    """Carrier paths changed between the proof base and the current base."""
    try:
        git(root, "cat-file", "-e", proof["baseCommit"] + "^{commit}")
    except subprocess.CalledProcessError as error:
        raise ValueError(
            f"proof baseCommit is not in this checkout: {proof['baseCommit']}"
        ) from error
    return set(_diff_paths(root, f"{proof['baseCommit']}..{base}"))


def _frame_carriers(root: Path, key: str) -> dict[str, Path]:
    """Documentation carriers of a frame that has no catalog slot."""
    image = frame_image_path(root, key)
    return {
        frame_relpath(root, key): image
        if image is not None
        else root / frame_relpath(root, key),
    }


def _slotless_unchanged_issues(
    root: Path, base: str, key: str, verdict: dict
) -> list[str]:
    issues: list[str] = []
    pixels_moved = _base_pixels_moved(root, base, verdict, key)
    for relpath, current in _frame_carriers(root, key).items():
        if _same_as_base(root, base, relpath, current):
            continue
        if pixels_moved:
            message = (
                f"base moved for frame {key}: merge the base into the branch, "
                "no recapture needed"
            )
            if message not in issues:
                issues.append(message)
            continue
        if (
            current.is_file()
            and pixel_digest(current) == verdict["pixelDigest"]
            and _master_restamped(root, base, verdict, relpath)
        ):
            continue
        issues.append(f"frame {key}: {relpath} differs from {base}")
    return issues


def _slotless_frame_issues(
    root: Path, base: str, proof: dict, key: str, verdict: dict
) -> list[str]:
    """Verdicts for registry frames behind no catalog slot still bind files."""
    if verdict["changed"]:
        return _slotless_changed_issues(root, base, key, verdict)
    return _slotless_unchanged_issues(root, base, key, verdict)
