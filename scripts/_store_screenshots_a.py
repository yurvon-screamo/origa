"""Part of store_screenshots.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
from typing import Sequence
from _store_screenshots_contract import (
    read_json,
)
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    repo_root,  # noqa: F401
    manifest_record,  # noqa: F401
    write_frame,  # noqa: F401
    proof_slot_record,  # noqa: F401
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
