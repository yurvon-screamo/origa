"""Part of _store_screenshots_contract_h.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import subprocess
from pathlib import Path
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)
from _store_screenshots_png import (
    EMPTY_DIGEST,
    pixel_digest,
    pixel_digest_bytes,
    png_size,
    read_proof,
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
from _store_screenshots_contract_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    read_json,
    _pixels_digest_at,
    _verdict_base_digest,
    _base_pixels_moved,
    _changed_slot_issues,
)
from _store_screenshots_contract_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _master_restamped,
    _same_as_base,
    _carrier_files,
    _unchanged_slot_issues,
)
from _store_screenshots_contract_e import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _slotless_changed_issues,
    _descriptor_block,
    _resolve_candidates,
)
from _store_screenshots_contract_f import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    STORE_ASSETS_RELPATH,
    EXPECTED_STORES,
    write_json,
    known_channels,
    catalog_slots,
    preset_id,
    _proof_records,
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
