"""Frame-deletion guard for the store-screenshot contract (uwuwu#2863).

Extracted from the store-screenshots contract modules so the claim matching of
documentation frames lives in one small module next to the contract
that consumes it. The store carrier stays absolutely undeletable; a
documentation PNG may be deleted only when no live inventory state and
no store slot claims it (fail-closed when either source is unreadable).
"""

from __future__ import annotations

import json
import posixpath
import tomllib
from pathlib import Path
from typing import Final, Iterable

STORE_DIR: Final[str] = "docs/store-screenshots"
CATALOG_RELPATH: Final[str] = f"{STORE_DIR}/catalog.json"
MANIFEST_RELPATH: Final[str] = f"{STORE_DIR}/manifest.json"
FEATURES_RELPATH: Final[str] = "end2end/documentation/features"
PROOFS_DIR: Final[str] = f"{STORE_DIR}/proofs"
STORE_README_RELPATH: Final[str] = f"{STORE_DIR}/README.md"
INVENTORY_RELPATH: Final[str] = "end2end/documentation/inventory.toml"
# Mirrors the contract's catalog schema; a bump there must land here too.
CATALOG_SCHEMA: Final[int] = 1


def is_proof_path(path: str) -> bool:
    return path.startswith(f"{PROOFS_DIR}/") and path.endswith(".json")


def screen_pattern_matches(pattern: str, screen: str) -> bool:
    """The documentation contract's matcher (`matchesScreenPattern`)."""
    return (
        screen.startswith(pattern[:-1]) if pattern.endswith("*") else pattern == screen
    )


def inventory_states(root: Path) -> list[dict] | None:
    """The live inventory's states, or None when unreadable (fail-closed)."""
    try:
        with (root / INVENTORY_RELPATH).open("rb") as handle:
            data = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError):
        return None
    states = data.get("states")
    return states if isinstance(states, list) else None


def features_frame_claimed(
    key: str,
    states: list[dict] | None,
    slot_frames: set[str] | None,
) -> bool:
    """Whether an inventory state or a store slot claims this frame key.

    Mirrors `owningStatesForFrame` (end2end/shots/frames.ts): covered,
    non-alias, scenario, viewport and screen pattern. An unreadable
    inventory or catalog claims everything — fail-closed (uwuwu#2863).
    """
    if states is None or slot_frames is None or key in slot_frames:
        return True
    parts = key.split("--")
    if len(parts) < 4:
        return True
    scenario, viewport = parts[0], parts[-2]
    screen = "--".join(parts[1:-2])
    return any(
        state.get("status") == "covered"
        and "aliasOf" not in state
        and state.get("scenario") == scenario
        and viewport in state.get("viewports", [])
        and any(
            screen_pattern_matches(str(pattern), screen)
            for pattern in state.get("screens", [])
        )
        for state in states
    )


def catalog_slot_frames(root: Path) -> set[str] | None:
    """Frame keys of every catalog slot, or None when unreadable.

    The lenient sibling of the contract's strict `load_catalog`: any
    failure (missing file, bad JSON, foreign schema) fails closed.
    """
    try:
        with (root / CATALOG_RELPATH).open(encoding="utf-8") as handle:
            catalog = json.load(handle)
        if catalog.get("schema") != CATALOG_SCHEMA:
            return None
        slots = catalog["slots"]
    except Exception:  # noqa: BLE001 - unreadable catalog fails closed
        return None
    return {str(slot["frame"]) for slot in slots}


def deletion_issues(
    root: Path,
    removed: Iterable[str],
) -> list[str]:
    """Guard frame deletions.

    The store carrier stays absolutely undeletable. A documentation PNG
    may be deleted only when no live inventory state and no store slot
    claims it; every other path under the features tree stays loud.
    The inventory and catalog are loaded at most once per call, also in
    the fail-closed branch where both stay unreadable.
    """
    states: list[dict] | None = None
    slot_frames: set[str] | None = None
    loaded = False
    issues: list[str] = []
    for path in removed:
        if is_proof_path(path) or path in (STORE_README_RELPATH, MANIFEST_RELPATH):
            continue
        if path.startswith(f"{STORE_DIR}/"):
            issues.append(f"deletion of {path} is not supported — restore the frame")
        elif path.startswith(f"{FEATURES_RELPATH}/"):
            if not path.endswith(".png"):
                issues.append(
                    f"deletion of {path} is not supported — restore the frame"
                )
                continue
            if not loaded:
                states = inventory_states(root)
                slot_frames = catalog_slot_frames(root)
                loaded = True
            key = posixpath.basename(path)[: -len(".png")]
            if features_frame_claimed(key, states, slot_frames):
                issues.append(
                    f"deletion of {path} is not supported — restore the frame"
                )
    return issues
