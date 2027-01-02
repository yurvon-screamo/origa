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

from _store_screenshots_catalog import load_catalog, validate
from _store_screenshots_deletion import MANIFEST_RELPATH, PROOFS_DIR, STORE_DIR
from _store_screenshots_frames import frame_image_path, read_shot
from _store_screenshots_manifest import (
    base_manifest_entries,
    fragment_relpath,
    manifest_fragment_paths,
    read_json,
    read_manifest_entries,
    sha256_of,
    write_json,
)
from _store_screenshots_git import git_show_bytes, head_commit
from _store_screenshots_png import pixel_digest, png_size, read_proof
from _store_screenshots_proof_gate import proof_issues
from _store_screenshots_reproducibility import reproducibility_issues
from _store_screenshots_proof import read_proof_file, redundant_proofs


def repo_root() -> Path:
    """Repository root, independent of the caller's working directory."""
    return Path(__file__).resolve().parents[1]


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


def write_frame(root: Path, slot: dict, data: bytes) -> Path:
    """Write one catalog slot, creating its store folder when needed."""
    target = root / STORE_DIR / slot["file"]
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    return target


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


def gate_issues(root: Path, base: str) -> list[str]:
    """Per-slot carrier consistency against the base (task #2834).

    A slot's fragment and its store frame move together: comparing entry
    dicts and frame bytes per slot (not paths globally) keeps the PR1
    migration itself green — base entries read from the legacy manifest
    equal the fragments written from them.
    """
    issues: list[str] = []
    current = read_manifest_entries(root)
    base_entries = base_manifest_entries(root, base)
    for slot in load_catalog(root)["slots"]:
        slot_id = str(slot["id"])
        fragment_changed = current.get(slot_id) != base_entries.get(slot_id)
        base_bytes = git_show_bytes(root, base, f"{STORE_DIR}/{slot['file']}")
        target = root / STORE_DIR / slot["file"]
        frame_changed = (base_bytes is None) != (not target.is_file()) or (
            base_bytes is not None
            and target.is_file()
            and target.read_bytes() != base_bytes
        )
        if fragment_changed and not frame_changed:
            issues.append(
                f"slot {slot_id}: manifest fragment changed without a refreshed frame"
            )
        if frame_changed and not fragment_changed:
            issues.append(
                f"slot {slot_id}: store frame changed without a refreshed fragment"
            )
    return issues


def changed_since(root: Path, base: str) -> list[str]:
    """Files of the merge-base range, so a shared ancestor is handled."""
    result = subprocess.run(
        ["git", "-C", str(root), "diff", "--name-only", f"{base}...HEAD"],
        capture_output=True,
        text=True,
        check=True,
    )
    return [line for line in result.stdout.splitlines() if line]


def deleted_since(root: Path, base: str) -> list[str]:
    """Paths removed in the PR range, so a silent frame loss is loud."""
    result = subprocess.run(
        [
            "git",
            "-C",
            str(root),
            "diff",
            "--name-only",
            "--diff-filter=D",
            f"{base}...HEAD",
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    return [line for line in result.stdout.splitlines() if line]


def check(root: Path, base: str) -> list[str]:
    """Validate the carrier and apply the PR gate to the change set."""
    changed = changed_since(root, base)
    deleted = deleted_since(root, base)
    return (
        validate(root)
        + gate_issues(root, base)
        + proof_issues(root, base, changed, deleted)
        + reproducibility_issues(root)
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
