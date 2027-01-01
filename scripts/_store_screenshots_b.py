"""Part of store_screenshots.py, extracted without behavior change (uwuwu#3493)."""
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
from _store_screenshots_git import git_show_bytes, head_commit
from _store_screenshots_proof import read_proof_file, redundant_proofs
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    repo_root,
    run_entries,
    manifest_record,
    write_frame,
    proof_slot_record,
)
from _store_screenshots_b_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    write_manifest_fragments,
    _baseline_frame,
    compact_proofs,
)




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

