"""Prepare and guard the store screenshot folder (task #1778, ADR-067/068/089).

The folder holds baseline frames for store listing preparation and PR diffs.
Published assets keep living in the CDN under ``docs/media/store-assets.json``
(ADR-068). This script owns the local carrier and its proof:

    python scripts/store_screenshots.py prepare [--run DIR]
    python scripts/store_screenshots.py validate
    python scripts/store_screenshots.py check --base origin/master

``prepare`` copies one frame per catalog slot from a shots run, from a proof
or from the tracked baseline frames into ``docs/store-screenshots/<store>/``
and writes the manifest. Both ``prepare`` paths then compact ``proofs/``:
a proof file whose every verdict is superseded by a later verdict for the
same frame is deleted (task #3324), so the folder stops growing. ``validate`` checks that files, manifest and registry
agree and that no frame is a copy of a legacy CDN asset. ``check`` adds the PR
gate: a UI change needs a full proof, and the committed frames, registry rows
and manifest are compared with that proof's verdicts instead of requiring a
fresh commit for every slot. Any path under ``origa_ui/`` that can alter
pixels is a UI change; non-visual files are listed in the contract module.
"""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import sys
from pathlib import Path
from typing import Sequence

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
from _store_screenshots_proof import read_proof_file, redundant_proofs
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
from _store_screenshots_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    prepare_with_proof,  # noqa: F401
    gate_issues,  # noqa: F401
    changed_since,  # noqa: F401
    deleted_since,  # noqa: F401
    check,  # noqa: F401
)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)

    prepare_parser = commands.add_parser(
        "prepare", help="lay out frames and write the manifest"
    )
    prepare_parser.add_argument(
        "--run",
        action="append",
        help="shots run directory with manifest.*.json (repeat for several locales)",
    )
    prepare_parser.add_argument(
        "--proof",
        help="proof path under docs/store-screenshots/proofs/ (needs --base)",
    )
    prepare_parser.add_argument(
        "--base", help="git ref of the proof base (needs --proof)"
    )

    commands.add_parser("validate", help="check the carrier against the catalog")

    commands.add_parser(
        "compact-proofs",
        help="delete proof files whose every verdict a later proof supersedes",
    )

    commands.add_parser("scenarios", help="list scenario ids needed by the catalog")

    check_parser = commands.add_parser("check", help="validate and apply the PR gate")
    check_parser.add_argument("--base", required=True, help="git ref of the PR base")

    args = parser.parse_args(argv)
    root = repo_root()
    if args.command == "compact-proofs":
        compact_proofs(root)
        return 0
    if args.command == "scenarios":
        catalog = load_catalog(root)
        print(
            ",".join(
                sorted({slot["frame"].split("--", 1)[0] for slot in catalog["slots"]})
            )
        )
        return 0
    try:
        if args.command == "prepare":
            if bool(args.proof) != bool(args.base):
                raise ValueError("--proof and --base must be given together")
            if args.proof:
                return prepare_with_proof(
                    root,
                    [Path(run) for run in args.run] if args.run else None,
                    args.proof,
                    args.base,
                )
            return prepare(root, [Path(run) for run in args.run] if args.run else None)
        issues = (
            validate(root) if args.command == "validate" else check(root, args.base)
        )
    except (
        OSError,
        ValueError,
        KeyError,
        struct.error,
        subprocess.CalledProcessError,
        json.JSONDecodeError,
    ) as error:
        print(f"store-screenshots: {error}", file=sys.stderr)
        return 1
    for issue in issues:
        print(f"store-screenshots: {issue}", file=sys.stderr)
    if issues:
        return 1
    print("store-screenshots: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
