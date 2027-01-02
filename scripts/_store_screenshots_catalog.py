"""Catalog validation: does the carrier agree with itself?

The slot catalog shape (stores, channels, files), each manifest
fragment against its slot and its documentation frame, and the legacy
manifest's absence. validate() is the whole carrier check the CLI
runs; the proof gate and reproducibility are separate modules.
"""

from __future__ import annotations

from pathlib import Path
from typing import Final

from _store_screenshots_deletion import (
    CATALOG_RELPATH,
    MANIFEST_RELPATH,
    STORE_DIR,
)
from _store_screenshots_frames import read_shot
from _store_screenshots_manifest import (
    FRAGMENT_FIELDS,
    MANIFEST_DIR,
    manifest_fragment_paths,
    read_json,
    read_manifest_entries,
    sha256_of,
)
from _store_screenshots_png import png_size, read_proof

SCHEMA: Final[int] = 1
EXPECTED_STORES: Final[tuple[str, ...]] = (
    "app-store",
    "google-play",
    "rustore",
    "microsoft-store",
)
STORE_ASSETS_RELPATH: Final[str] = "docs/media/store-assets.json"


def load_catalog(root: Path) -> dict:
    """Read the slot catalog and refuse a foreign schema."""
    catalog = read_json(root / CATALOG_RELPATH)
    if catalog.get("schema") != SCHEMA:
        raise ValueError(
            f"catalog schema is {catalog.get('schema')!r}, this script speaks {SCHEMA!r}"
        )
    return catalog


def known_channels(root: Path) -> set[str]:
    """Channels the ADR-068 registry knows about."""
    registry = read_json(root / STORE_ASSETS_RELPATH)
    return {str(asset["channel"]) for asset in registry["assets"]}


def legacy_shas(root: Path) -> set[str]:
    """Hashes of published legacy assets — never reuse their pixels."""
    registry = read_json(root / STORE_ASSETS_RELPATH)
    return {str(asset["sha256"]) for asset in registry["assets"]}


def catalog_slots(root: Path, catalog: dict) -> tuple[list[str], dict[str, dict]]:
    """Check the catalog shape and index its slots."""
    issues: list[str] = []
    stores = {str(store["id"]) for store in catalog.get("stores", [])}
    if stores != set(EXPECTED_STORES):
        issues.append(f"catalog stores {sorted(stores)} != {list(EXPECTED_STORES)}")

    channels = known_channels(root)
    slots: dict[str, dict] = {}
    for slot in catalog.get("slots", []):
        slot_id = str(slot["id"])
        if slot_id in slots:
            issues.append(f"duplicate catalog slot {slot_id}")
        slots[slot_id] = slot
        if slot["store"] not in stores:
            issues.append(f"slot {slot_id}: unknown store {slot['store']}")
        if not slot["file"].startswith(f"{slot['store']}/"):
            issues.append(f"slot {slot_id}: file is outside its store folder")
        if slot["channel"] is not None and slot["channel"] not in channels:
            issues.append(f"slot {slot_id}: unknown registry channel {slot['channel']}")
    return issues, slots


def entry_issues(root: Path, slot_id: str, slot: dict, entry: dict) -> list[str]:
    """Check one manifest row against its catalog slot and documentation frame."""
    issues: list[str] = []
    if entry.get("frame") != slot["frame"]:
        issues.append(f"slot {slot_id}: manifest frame drifted from the catalog")
    if entry.get("channel") != slot["channel"]:
        issues.append(f"slot {slot_id}: manifest channel drifted from the catalog")
    # Squash and rebase merges are enabled in this repository, so a capture
    # commit need not be reachable from HEAD. Freshness is proved by the PR
    # proof and its verdicts, not by ancestry.
    commit = str(entry.get("commit", ""))
    if len(commit) != 40 or any(char not in "0123456789abcdef" for char in commit):
        issues.append(f"slot {slot_id}: malformed capture commit")
    if not entry.get("capturedAt"):
        issues.append(f"slot {slot_id}: no capture time in the manifest")

    frame_key = str(slot["frame"])
    shot = read_shot(root, frame_key)
    if shot is None:
        return issues + [f"slot {slot_id}: no documentation frame {frame_key}"]
    if shot.get("commit") and commit != shot["commit"]:
        issues.append(
            f"slot {slot_id}: capture commit differs from the documentation frame stamp"
        )
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return issues + [f"slot {slot_id}: frame file is absent: {slot['file']}"]

    digest = sha256_of(target)
    if digest != entry["sha256"]:
        issues.append(f"slot {slot_id}: frame sha256 differs from the manifest")
    if entry.get("bytes") != target.stat().st_size:
        issues.append(f"slot {slot_id}: frame size in bytes differs from the file")
    if digest != shot["sha256"]:
        issues.append(f"slot {slot_id}: frame drifted from the documentation frame")
    if png_size(target) != (shot["width"], shot["height"]):
        issues.append(f"slot {slot_id}: frame size differs from the shot")

    proof = read_proof(target)
    if proof is None:
        if entry.get("proof") != "registry-only":
            issues.append(f"slot {slot_id}: undecided proof status")
    elif entry.get("proof") != "stamped":
        issues.append(f"slot {slot_id}: proof stamp not declared in the manifest")
    elif proof["commit"] != commit or proof["screen"] != shot.get("screen"):
        issues.append(f"slot {slot_id}: proof stamp disagrees with the provenance")
    return issues


def manifest_issues(
    root: Path, entries: dict[str, dict], slots: dict[str, dict]
) -> list[str]:
    """Check manifest fragments, orphan entries and legacy reuse."""
    issues: list[str] = []
    for slot_id, slot in slots.items():
        entry = entries.get(slot_id)
        if entry is None:
            issues.append(f"slot {slot_id}: no manifest fragment")
            continue
        if set(entry.keys()) != set(FRAGMENT_FIELDS):
            issues.append(
                f"slot {slot_id}: manifest fragment fields drifted "
                f"({sorted(entry.keys())} != {sorted(FRAGMENT_FIELDS)})"
            )
            continue
        issues.extend(entry_issues(root, slot_id, slot, entry))
    for slot_id in entries.keys() - slots.keys():
        issues.append(f"manifest entry {slot_id} has no catalog slot")

    legacy = legacy_shas(root)
    for entry in entries.values():
        if entry.get("sha256") in legacy:
            issues.append(
                f"entry {entry['id']}: a legacy CDN asset was reused as a frame"
            )
    return issues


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
