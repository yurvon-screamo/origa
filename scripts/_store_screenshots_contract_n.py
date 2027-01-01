"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Final
from _store_screenshots_git import (
    diff_paths_between,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    frame_relpath,  # noqa: F401
    _scope_issues,  # noqa: F401
    slot_anchor,  # noqa: F401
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
from _store_screenshots_contract_h import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    legacy_shas,  # noqa: F401
    _frame_paths,  # noqa: F401
    _base_moved_paths,  # noqa: F401
    _deletion_issues,  # noqa: F401
    _frame_carriers,  # noqa: F401
    _slotless_unchanged_issues,  # noqa: F401
    _slotless_frame_issues,  # noqa: F401
    _cached_text,  # noqa: F401
)
from _store_screenshots_contract_j import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    END2END_CATALOG,  # noqa: F401
    SCENARIOS_DIR,  # noqa: F401
    PRESETS_DIR,  # noqa: F401
    BARREL_LEAVES,  # noqa: F401
    IMPORT_RE,  # noqa: F401
    preset_relpath,  # noqa: F401
    _import_closure,  # noqa: F401
)
from _store_screenshots_contract_l import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FRAGMENT_FIELDS,  # noqa: F401
    manifest_fragment_paths,  # noqa: F401
    read_manifest_entries,  # noqa: F401
    manifest_issues,  # noqa: F401
)
from _store_screenshots_contract_m import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    SCHEMA,  # noqa: F401
    load_catalog,  # noqa: F401
    proof_issues,  # noqa: F401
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
