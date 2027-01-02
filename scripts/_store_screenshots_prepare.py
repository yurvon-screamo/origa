"""The plain prepare path: lay out one baseline frame per catalog slot
from a shots run (or the tracked documentation frames) and compact the
superseded proof files afterwards."""

from __future__ import annotations

from pathlib import Path
from typing import Sequence

from _store_screenshots_catalog import load_catalog
from _store_screenshots_deletion import PROOFS_DIR
from _store_screenshots_frames import frame_image_path, read_shot
from _store_screenshots_git import head_commit
from _store_screenshots_manifest import read_json, read_manifest_entries
from _store_screenshots_proof import redundant_proofs

from _store_screenshots_manifest_write import (
    manifest_record,
    write_frame,
    write_manifest_fragments,
)


def run_entries(run_dirs: Sequence[Path]) -> tuple[dict[str, tuple[dict, Path]], str]:
    """Index one or more shots runs by frame key, plus the run label."""
    entries: dict[str, tuple[dict, Path]] = {}
    labels: set[str] = set()
    for run_dir in run_dirs:
        for manifest in sorted(run_dir.glob("manifest.*.json")):
            data = read_json(manifest)
            label = str(data.get("label") or "")
            labels.add(label or run_dir.name)
            for entry in data.get("entries", []):
                key = "{}--{}--{}--{}".format(
                    entry["scenario"],
                    entry["screen"],
                    entry["viewport"],
                    entry["locale"],
                )
                entries[key] = (entry, manifest.parent / entry["file"])
    return entries, ",".join(sorted(labels))


def _baseline_frame(
    root: Path, slot: dict, key: str, previous_entries: dict
) -> tuple[Path, str, str]:
    """Repo-baseline source frame plus its provenance (stamp, else manifest)."""
    source = frame_image_path(root, key)
    if source is None:
        raise ValueError(f"no documentation frame for {key}: capture it first")
    shot = read_shot(root, key) or {}
    previous_entry = previous_entries.get(str(slot["id"]), {})
    captured_at = str(previous_entry.get("capturedAt", ""))
    commit = str(shot.get("commit") or previous_entry.get("commit", ""))
    return source, captured_at, commit


def prepare(root: Path, run_dirs: Sequence[Path] | None) -> int:
    """Lay out one baseline frame per catalog slot and write the manifest."""
    catalog = load_catalog(root)
    head = head_commit(root)
    run, label = run_entries(run_dirs) if run_dirs else ({}, "repo-baseline")
    if run_dirs and not run:
        raise ValueError(
            "--run needs at least one manifest.*.json in the given directories"
        )
    previous_entries = read_manifest_entries(root)
    records: list[dict] = []
    for slot in catalog["slots"]:
        key = slot["frame"]
        if run:
            if key not in run:
                raise ValueError(f"the run has no frame {key}: capture it first")
            entry, source = run[key]
            captured_at = str(entry.get("capturedAt", ""))
            commit = str(entry.get("commit", ""))
            if commit != head:
                raise ValueError(
                    f"the run of {key} is from {commit[:8]}, not HEAD {head[:8]}: recapture"
                )
        else:
            source, captured_at, commit = _baseline_frame(
                root, slot, key, previous_entries
            )
        write_frame(root, slot, source.read_bytes())
        records.append(
            manifest_record(
                root,
                slot,
                {"key": key, "capturedAt": captured_at, "commit": commit},
            )
        )
    source = "harness-run" if run else "repo-baseline"
    write_manifest_fragments(root, records)
    print(f"Prepared {len(records)} store frames from {source} ({label})")
    compact_proofs(root)
    return 0


def compact_proofs(root: Path) -> int:
    """Delete superseded proof files; returns how many were removed."""
    removed = redundant_proofs(root)
    for path in removed:
        path.unlink()
    directory = root / PROOFS_DIR
    if directory.is_dir() and not any(directory.iterdir()):
        directory.rmdir()
    print(f"Compacted proofs ({len(removed)} removed)")
    return len(removed)
