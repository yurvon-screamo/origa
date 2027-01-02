"""The proof prepare path: lay out only the frames a PR proof marks as
changed, restoring every other slot byte-for-byte from the base."""

from __future__ import annotations

from copy import deepcopy
from pathlib import Path
from typing import Sequence

from _store_screenshots_catalog import load_catalog
from _store_screenshots_deletion import MANIFEST_RELPATH, STORE_DIR
from _store_screenshots_frames import frame_image_path, read_shot
from _store_screenshots_git import git_show_bytes
from _store_screenshots_manifest import base_manifest_entries
from _store_screenshots_manifest_write import (
    manifest_record,
    write_frame,
    write_manifest_fragments,
)
from _store_screenshots_png import pixel_digest
from _store_screenshots_prepare import compact_proofs, run_entries
from _store_screenshots_proof import read_proof_file


def proof_slot_record(root: Path, slot: dict, proof: dict, ctx: dict) -> dict:
    """One manifest row: changed frames from the run, the rest from the base."""
    base = ctx["base"]
    run = ctx["run"]
    base_entries = ctx["base_entries"]
    key = str(slot["frame"])
    verdict = proof["frames"].get(key)
    if verdict is not None and verdict["changed"]:
        capture_commit = str(verdict["captureCommit"])
        if key in run:
            entry, source = run[key]
            if str(entry.get("commit", "")) != capture_commit:
                raise ValueError(
                    f"the run of {key} is not from the proof capture commit: recapture"
                )
            captured_at = str(entry.get("capturedAt", ""))
        else:
            source = frame_image_path(root, key)
            if source is None:
                raise ValueError(f"no documentation frame for {key}: capture it first")
            shot = read_shot(root, key) or {}
            if str(shot.get("commit", "")) != capture_commit:
                raise ValueError(
                    f"the tracked frame {key} is not from the proof capture commit"
                )
            captured_at = str(verdict["capturedAt"])
        write_frame(root, slot, source.read_bytes())
        if pixel_digest(root / STORE_DIR / slot["file"]) != verdict["pixelDigest"]:
            raise ValueError(f"frame {key} differs from its proof pixelDigest")
        return manifest_record(
            root,
            slot,
            {"key": key, "capturedAt": captured_at, "commit": capture_commit},
        )

    # An unchanged verdict, or a slot outside a partial proof, is restored
    # from the base byte-for-byte — including its manifest row.
    data = git_show_bytes(root, base, f"{STORE_DIR}/{slot['file']}")
    if data is None:
        raise ValueError(f"base has no unchanged frame {slot['file']}")
    write_frame(root, slot, data)
    previous = base_entries.get(str(slot["id"]))
    if previous is None:
        raise ValueError(f"base manifest has no entry for {slot['id']}")
    if previous.get("frame") != key:
        raise ValueError(f"base entry for {slot['id']} drifted from the catalog")
    return deepcopy(previous)


def prepare_with_proof(
    root: Path,
    run_dirs: Sequence[Path] | None,
    proof_path: str,
    base: str,
) -> int:
    """Lay out only the frames the PR proof marks as changed."""
    proof = read_proof_file(root / proof_path)
    if proof is None:
        raise ValueError(f"no proof at {proof_path}: recapture with --base --proof")
    base_entries = base_manifest_entries(root, base)
    if not base_entries:
        raise ValueError(
            f"base has no store manifest: {base}:{MANIFEST_RELPATH} "
            f"or fragments under {base}:docs/store-screenshots/manifest/"
        )
    run, _ = run_entries(run_dirs) if run_dirs else ({}, "")
    if run_dirs and not run:
        raise ValueError(
            "--run needs at least one manifest.*.json in the given directories"
        )

    ctx = {"base": base, "run": run, "base_entries": base_entries}
    records = [
        proof_slot_record(root, slot, proof, ctx)
        for slot in load_catalog(root)["slots"]
    ]
    write_manifest_fragments(root, records)
    changed = sum(1 for verdict in proof["frames"].values() if verdict["changed"])
    print(f"Prepared {len(records)} store frames from proof ({changed} changed)")
    compact_proofs(root)
    return 0
