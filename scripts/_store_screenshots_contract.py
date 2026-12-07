"""Contracts and validation for the store screenshot folder (task #1778).

This module owns the carrier facts: the slot catalog, the manifest and the
comparison against the shots registry and the ADR-068 media registry. The CLI
in ``store_screenshots.py`` uses it for both preparation and validation.
"""

from __future__ import annotations

import hashlib
import json
import struct
from pathlib import Path
from typing import Final

SCHEMA: Final[int] = 1
STORE_DIR: Final[str] = "docs/store-screenshots"
CATALOG_RELPATH: Final[str] = f"{STORE_DIR}/catalog.json"
MANIFEST_RELPATH: Final[str] = f"{STORE_DIR}/manifest.json"
BASE_IMAGES_RELPATH: Final[str] = "docs/ui-screenshots/images"
SHOT_REGISTRY_RELPATH: Final[str] = "docs/ui-screenshots/shots"
STORE_ASSETS_RELPATH: Final[str] = "docs/media/store-assets.json"
UI_PREFIX: Final[str] = "origa_ui/src/"
EXPECTED_STORES: Final[tuple[str, ...]] = (
    "app-store",
    "google-play",
    "rustore",
    "microsoft-store",
)


def read_json(path: Path) -> dict:
    """Read a JSON object; an unreadable contract is a loud failure."""
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path: Path, payload: dict) -> None:
    """Write a JSON object with a stable key order and a trailing newline."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )


def sha256_of(path: Path) -> str:
    """SHA256 of a file, streamed."""
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def png_size(path: Path) -> tuple[int, int]:
    """Pixel dimensions from the PNG header, not from a label."""
    with path.open("rb") as handle:
        header = handle.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"not a PNG file: {path}")
    return struct.unpack(">II", header[16:24])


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
    """Check one manifest row against its catalog slot and shot registry."""
    issues: list[str] = []
    if entry.get("frame") != slot["frame"]:
        issues.append(f"slot {slot_id}: manifest frame drifted from the catalog")
    if entry.get("channel") != slot["channel"]:
        issues.append(f"slot {slot_id}: manifest channel drifted from the catalog")
    if not entry.get("commit") or not entry.get("capturedAt"):
        issues.append(f"slot {slot_id}: no provenance in the manifest")

    frame_key = str(slot["frame"])
    shot_path = root / SHOT_REGISTRY_RELPATH / f"{frame_key}.json"
    if not shot_path.is_file():
        return issues + [f"slot {slot_id}: no shot registry entry {frame_key}"]
    shot = read_json(shot_path)
    target = root / STORE_DIR / slot["file"]
    if not target.is_file():
        return issues + [f"slot {slot_id}: frame file is absent: {slot['file']}"]

    digest = sha256_of(target)
    if digest != entry["sha256"]:
        issues.append(f"slot {slot_id}: frame sha256 differs from the manifest")
    if digest != shot["sha256"]:
        issues.append(f"slot {slot_id}: frame drifted from the shots registry")
    if png_size(target) != (shot["width"], shot["height"]):
        issues.append(f"slot {slot_id}: frame size differs from the shot")
    return issues


def manifest_issues(root: Path, manifest: dict, slots: dict[str, dict]) -> list[str]:
    """Check manifest rows, orphan entries and legacy reuse."""
    issues: list[str] = []
    entries = {str(entry["id"]): entry for entry in manifest.get("entries", [])}
    for slot_id, slot in slots.items():
        entry = entries.get(slot_id)
        if entry is None:
            issues.append(f"slot {slot_id}: no manifest entry")
            continue
        issues.extend(entry_issues(root, slot_id, slot, entry))
    for slot_id in entries.keys() - slots.keys():
        issues.append(f"manifest entry {slot_id} has no catalog slot")

    legacy = legacy_shas(root)
    for entry in manifest.get("entries", []):
        if entry.get("sha256") in legacy:
            issues.append(
                f"entry {entry['id']}: a legacy CDN asset was reused as a frame"
            )
    return issues


def validate(root: Path) -> list[str]:
    """Check the carrier: catalog, files, manifest and shot registry agree."""
    issues, slots = catalog_slots(root, load_catalog(root))
    manifest_path = root / MANIFEST_RELPATH
    if not manifest_path.is_file():
        return issues + [f"manifest is absent: run prepare ({MANIFEST_RELPATH})"]
    manifest = read_json(manifest_path)
    if manifest.get("schema") != SCHEMA:
        issues.append(f"manifest schema is {manifest.get('schema')!r}")
    return issues + manifest_issues(root, manifest, slots)
