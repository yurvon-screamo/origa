"""Part of store_screenshots.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Sequence
from _store_screenshots_contract import (
    MANIFEST_RELPATH,
    base_manifest_entries,
    load_catalog,
)
from _store_screenshots_proof import read_proof_file
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    repo_root,  # noqa: F401
    run_entries,  # noqa: F401
    manifest_record,  # noqa: F401
    write_frame,  # noqa: F401
    proof_slot_record,  # noqa: F401
)
from _store_screenshots_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    write_manifest_fragments,  # noqa: F401
    _baseline_frame,  # noqa: F401
    prepare,  # noqa: F401
    compact_proofs,  # noqa: F401
)
from _store_screenshots_c_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    gate_issues,  # noqa: F401
    changed_since,  # noqa: F401
    deleted_since,  # noqa: F401
    check,  # noqa: F401
)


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
