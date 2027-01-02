"""Manifest fragments: the per-slot records and their readers.

One fragment file per catalog slot (task #2834), field set strict. The
HEAD reader sees fragments only; the base reader keeps the legacy
single-file fallback for bases predating the fragment split. JSON and
hash IO helpers live here because every carrier module reads through
them.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import Final

from _store_screenshots_deletion import MANIFEST_RELPATH, STORE_DIR
from _store_screenshots_git import git, git_show_json

MANIFEST_DIR: Final[str] = f"{STORE_DIR}/manifest"
# One fragment per catalog slot (task #2834): the record is the whole file,
# so two branches touching different slots merge without a shared carrier.
# The field set is strict — a drifted fragment is a loud validation error.
FRAGMENT_FIELDS: Final[tuple[str, ...]] = (
    "id",
    "store",
    "file",
    "sha256",
    "bytes",
    "width",
    "height",
    "frame",
    "viewport",
    "locale",
    "channel",
    "proof",
    "capturedAt",
    "commit",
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


def fragment_relpath(slot_id: str) -> str:
    """Manifest fragment of a slot: ``manifest/<store>/<name>.json``.

    The slot id is ``<store>/<name>`` (e.g. ``app-store/iphone-home-ru``),
    so the fragment is ``manifest/app-store/iphone-home-ru.json``.
    """
    store, _, name = slot_id.partition("/")
    return f"{MANIFEST_DIR}/{store}/{name}.json"


def fragment_slot_id(relpath: str) -> str:
    """Slot id named by a fragment path (inverse of `fragment_relpath`)."""
    parts = relpath.replace("\\", "/").split("/")
    # [..., "manifest", "<store>", "<name>.json"]
    return f"{parts[-2]}/{parts[-1][: -len('.json')]}"


def manifest_fragment_paths(root: Path) -> dict[str, Path]:
    """Working-tree fragments keyed by the slot id their path names."""
    directory = root / MANIFEST_DIR
    if not directory.is_dir():
        return {}
    found: dict[str, Path] = {}
    for path in sorted(directory.glob("*/*.json")):
        found[fragment_slot_id(path.relative_to(root).as_posix())] = path
    return found


def read_manifest_entries(root: Path) -> dict[str, dict]:
    """Current manifest entries by slot id, from HEAD fragments only.

    The legacy single ``manifest.json`` in HEAD is no longer read here
    (PR1 of task #2834 deleted that carrier); `validate` flags its
    presence. The base reader below keeps the legacy fallback for bases
    predating PR1 — its removal condition is recorded in the task body.
    """
    entries: dict[str, dict] = {}
    for path in manifest_fragment_paths(root).values():
        entry = read_json(path)
        entries[str(entry.get("id"))] = entry
    return entries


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
