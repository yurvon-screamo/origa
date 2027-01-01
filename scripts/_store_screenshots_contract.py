"""Contracts and validation for the store screenshot folder (task #1778).

This module owns the carrier facts: the slot catalog, the manifest, the
comparison against the documentation frames and the ADR-068 media registry, and the
checks that bind a frame to the tree it was captured from. The CLI in
``store_screenshots.py`` uses it for preparation and validation.
"""

from __future__ import annotations

import hashlib
import json
import posixpath
import re
import subprocess
from pathlib import Path
from typing import Final, Iterable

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
from _store_screenshots_deletion import (
    is_proof_path as _is_proof_path,
)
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
from _store_screenshots_proof import read_proof_file, verdict_anchor_key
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
from _store_screenshots_contract_i import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slot_issues,  # noqa: F401
    _unverified_slot_issues,  # noqa: F401
    _reference_moved_paths,  # noqa: F401
    _expand_spec,  # noqa: F401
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
from _store_screenshots_contract_k import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MANIFEST_DIR,  # noqa: F401
    fragment_relpath,  # noqa: F401
    base_manifest_entries,  # noqa: F401
    _is_carrier_path,  # noqa: F401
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
from _store_screenshots_contract_n import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    SHOTS_CLI,  # noqa: F401
    SHARED_INPUTS,  # noqa: F401
    _slot_starts,  # noqa: F401
    _slot_touched_inputs,  # noqa: F401
    reproducibility_issues,  # noqa: F401
)


# STORE_DIR, CATALOG_RELPATH, MANIFEST_RELPATH, FEATURES_RELPATH,
# PROOFS_DIR, STORE_README_RELPATH and INVENTORY_RELPATH live in
# _store_screenshots_deletion (uwuwu#2863 extraction) and are imported
# above so every existing reference keeps its name.
# One fragment per catalog slot (task #2834): the record is the whole file,
# so two branches touching different slots merge without a shared carrier.
# The field set is strict — a drifted fragment is a loud validation error.


# Non-visual inputs under the UI root. Everything else — public/ logos,
# fonts, build.rs, Cargo.toml, Trunk.toml — can change the pixels.


def validate(root: Path) -> list[str]:
    """Check the carrier: catalog, files, fragments and registry agree."""
    issues, slots = catalog_slots(root, load_catalog(root))
    fragments = manifest_fragment_paths(root)
    legacy_path = root / MANIFEST_RELPATH
    if legacy_path.is_file():
        issues.append(
            f"legacy manifest present: {MANIFEST_RELPATH} — run prepare "
            "to write per-slot fragments"
        )
    if not fragments:
        return issues + [
            f"manifest fragments are absent: run prepare ({MANIFEST_DIR}/<store>/<slot>.json)"
        ]
    for slot_id, path in fragments.items():
        entry = read_json(path)
        if str(entry.get("id")) != slot_id:
            issues.append(
                f"manifest fragment {path.relative_to(root).as_posix()}: "
                f"entry id {entry.get('id')!r} does not match its path"
            )
        if slot_id not in slots:
            issues.append(f"manifest fragment {slot_id} has no catalog slot")
    return issues + manifest_issues(root, read_manifest_entries(root), slots)


# --- Reproducibility from HEAD (task #2306) ---------------------------------
# A slot is reproducible when neither its capture inputs nor a visual core/UI
# input changed between its anchor tree and HEAD. The anchor is the latest
# committed proof verdict for the frame, falling back to the manifest commit.

# Descriptor projection of the documentation inventory (uwuwu#1844
# re-points the #2306 start set from the demolished catalog.ts).
# Shared harness files every capture runs through, re-derived on the tree
# after #2182 (capture-selective.ts and proof.ts included).
# inventory.generated.ts is NOT a start: it is a pure projection of
# inventory.toml (still a carrier) through gen-inventory.ts (still a
# start), so its content is already determined by two carriers. Counting
# it forced a recapture on every regeneration (uwuwu#3134, spike #3077).
# Barrels are closure leaves: following their imports would pull every
# scenario and preset into every slot, voiding the per-scenario cost bound.
# `end2end/pages/index.ts` is NOT a leaf: directory imports (`../pages`)
# reach page objects only through its re-exports, so they expand.
