"""Part of _store_screenshots_a.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path
from copy import deepcopy
from _store_screenshots_contract import (
    MANIFEST_RELPATH,
    PROOFS_DIR,
    STORE_DIR,
    base_manifest_entries,
    fragment_relpath,
    frame_image_path,
    manifest_fragment_paths,
    read_shot,
    load_catalog,
    png_size,
    proof_issues,
    read_json,
    read_manifest_entries,
    reproducibility_issues,
    sha256_of,
    validate,
    write_json,
)
from _store_screenshots_git import git_show_bytes, head_commit
from _store_screenshots_png import pixel_digest, read_proof

def repo_root() -> Path:
    """Repository root, independent of the caller's working directory."""
    return Path(__file__).resolve().parents[1]

def manifest_record(root: Path, slot: dict, facts: dict) -> dict:
    """Manifest row of a frame written from a source path."""
    target = root / STORE_DIR / slot["file"]
    width, height = png_size(target)
    stamp = read_proof(target)
    return {
        "id": slot["id"],
        "store": slot["store"],
        "file": slot["file"],
        "sha256": sha256_of(target),
        "bytes": target.stat().st_size,
        "width": width,
        "height": height,
        "frame": facts["key"],
        "viewport": slot["viewport"],
        "locale": slot["locale"],
        "channel": slot["channel"],
        "proof": "stamped" if stamp is not None else "registry-only",
        "capturedAt": facts["capturedAt"],
        "commit": facts["commit"],
    }

def write_frame(root: Path, slot: dict, data: bytes) -> Path:
    """Write one catalog slot, creating its store folder when needed."""
    target = root / STORE_DIR / slot["file"]
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    return target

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
