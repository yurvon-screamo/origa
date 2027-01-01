"""Part of _store_screenshots_b.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path
from typing import Sequence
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
from _store_screenshots_proof import read_proof_file, redundant_proofs

def write_manifest_fragments(root: Path, records: Sequence[dict]) -> None:
    """Write one fragment per slot and drop the legacy single manifest.

    Fragments with no record (a retired slot) are removed so `validate`
    sees exactly the catalog; the legacy ``manifest.json`` is unlinked —
    `prepare` never writes it again (task #2834).
    """
    expected = {fragment_relpath(str(record["id"])) for record in records}
    for record in records:
        write_json(root / fragment_relpath(str(record["id"])), record)
    for path in manifest_fragment_paths(root).values():
        relpath = path.relative_to(root).as_posix()
        if relpath not in expected:
            path.unlink()
    legacy = root / MANIFEST_RELPATH
    if legacy.is_file():
        legacy.unlink()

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
