"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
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
from _store_screenshots_git import (
    diff_paths_between,
    git,
    git_show_bytes,
    git_show_json,
    git_show_text,
    object_present,
)

MANIFEST_DIR: Final[str] = f"{STORE_DIR}/manifest"

def fragment_relpath(slot_id: str) -> str:
    """Manifest fragment of a slot: ``manifest/<store>/<name>.json``.

    The slot id is ``<store>/<name>`` (e.g. ``app-store/iphone-home-ru``),
    so the fragment is ``manifest/app-store/iphone-home-ru.json``.
    """
    store, _, name = slot_id.partition("/")
    return f"{MANIFEST_DIR}/{store}/{name}.json"

def base_manifest_entries(root: Path, ref: str) -> dict[str, dict]:
    """Manifest entries at a git ref: fragments there, else legacy file."""
    listing = git(root, "ls-tree", "-r", "--name-only", ref, "--", MANIFEST_DIR)
    entries: dict[str, dict] = {}
    for relpath in listing.splitlines():
        if relpath.endswith(".json"):
            entry = git_show_json(root, ref, relpath)
            if entry is not None:
                entries[str(entry.get("id"))] = entry
    if entries:
        return entries
    legacy = git_show_json(root, ref, MANIFEST_RELPATH)
    if legacy is None:
        return {}
    return {str(entry["id"]): entry for entry in legacy.get("entries", [])}

def _is_carrier_path(path: str) -> bool:
    """A path that holds frame bytes or a manifest fragment, not docs."""
    if path.startswith(f"{PROOFS_DIR}/") or path in (
        CATALOG_RELPATH,
        STORE_README_RELPATH,
    ):
        return False
    return path.startswith(f"{STORE_DIR}/") and (
        path.endswith(".png")
        or path == MANIFEST_RELPATH
        or (path.startswith(f"{MANIFEST_DIR}/") and path.endswith(".json"))
    )
