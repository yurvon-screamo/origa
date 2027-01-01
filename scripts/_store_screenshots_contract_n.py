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

from _store_screenshots_contract_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    frame_relpath,
    _scope_issues,
    slot_anchor,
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
from _store_screenshots_contract_h import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    legacy_shas,
    _frame_paths,
    _base_moved_paths,
    _deletion_issues,
    _frame_carriers,
    _slotless_unchanged_issues,
    _slotless_frame_issues,
    _cached_text,
)
from _store_screenshots_contract_j import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    END2END_CATALOG,
    SCENARIOS_DIR,
    PRESETS_DIR,
    BARREL_LEAVES,
    IMPORT_RE,
    preset_relpath,
    _import_closure,
)
from _store_screenshots_contract_l import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    FRAGMENT_FIELDS,
    manifest_fragment_paths,
    read_manifest_entries,
    manifest_issues,
)
from _store_screenshots_contract_m import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    SCHEMA,
    load_catalog,
    proof_issues,
)

SHOTS_CLI: Final[str] = "end2end/scripts/shots.ts"

SHARED_INPUTS: Final[tuple[str, ...]] = (
    "end2end/shots/inventory-toml.ts",
    "end2end/documentation/inventory.toml",
    "end2end/scripts/gen-inventory.ts",
    "end2end/shots/scenario.ts",
    "end2end/shots/types.ts",
    "end2end/shots/pin.ts",
    "end2end/shots/viewports.ts",
    "end2end/shots/config.ts",
    "end2end/shots/bundle.ts",
    "end2end/shots/capture.ts",
    "end2end/shots/capture-selective.ts",
    "end2end/shots/proof.ts",
    "end2end/shots/runner.ts",
    "end2end/shots/session.ts",
    "end2end/shots/seed.ts",
    "end2end/shots/manifest.ts",
    "end2end/shots/frames.ts",
    "end2end/shots/preflight.ts",
)

def _slot_starts(scenario: str, preset: str | None) -> set[str]:
    starts = set(SHARED_INPUTS)
    starts.add(SHOTS_CLI)
    starts.add(f"{SCENARIOS_DIR}/{scenario}.ts")
    if preset:
        starts.add(preset_relpath(preset))
    return starts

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
