"""Prepare and guard the store screenshot folder (task #1778, ADR-067/068/089).

The folder holds baseline frames for store listing preparation and PR diffs.
Published assets keep living in the CDN under ``docs/media/store-assets.json``
(ADR-068). This script owns the local carrier and its proof:

    python scripts/store_screenshots.py prepare [--run DIR]
    python scripts/store_screenshots.py validate
    python scripts/store_screenshots.py check --base origin/master

``prepare`` copies one frame per catalog slot from a shots run, from a proof
or from the tracked baseline frames into ``docs/store-screenshots/<store>/``
and writes the manifest. ``validate`` checks that files, manifest and registry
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
from datetime import datetime, timezone
from pathlib import Path
from typing import Iterable, Sequence

from copy import deepcopy

from _store_screenshots_contract import (
    MANIFEST_RELPATH,
    PROOFS_DIR,
    SCHEMA,
    STORE_DIR,
    frame_image_path,
    read_shot,
    load_catalog,
    png_size,
    proof_issues,
    read_json,
    reproducibility_issues,
    sha256_of,
    validate,
    write_json,
)
from _store_screenshots_git import git_show_bytes, git_show_json, head_commit
from _store_screenshots_png import pixel_digest, read_proof
from _store_screenshots_proof import read_proof_file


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
    previous_manifest = (
        read_json(root / MANIFEST_RELPATH)
        if (root / MANIFEST_RELPATH).is_file()
        else {}
    )
    previous_entries = {
        str(e.get("id")): e for e in previous_manifest.get("entries", [])
    }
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
    entries = sorted(records, key=lambda record: record["id"])
    source = "harness-run" if run else "repo-baseline"
    path = root / MANIFEST_RELPATH
    previous = read_json(path) if path.is_file() else {}
    unchanged = (
        previous.get("entries") == entries
        and previous.get("source") == source
        and previous.get("label") == label
    )
    generated_at = (
        previous.get("generatedAt")
        if unchanged
        else datetime.now(timezone.utc).isoformat()
    )
    manifest = {
        "schema": SCHEMA,
        "generatedAt": generated_at,
        "source": source,
        "label": label,
        "entries": entries,
    }
    write_json(root / MANIFEST_RELPATH, manifest)
    print(f"Prepared {len(records)} store frames from {manifest['source']}")
    return 0


def proof_slot_record(root: Path, slot: dict, proof: dict, ctx: dict) -> dict:
    """One manifest row: changed frames from the run, the rest from the base."""
    base = ctx["base"]
    run = ctx["run"]
    base_entries = ctx["base_entries"]
    key = str(slot["frame"])
    verdict = proof["frames"].get(key)
    if verdict is not None and verdict["changed"]:
        if key in run:
            entry, source = run[key]
            if str(entry.get("commit", "")) != proof["captureCommit"]:
                raise ValueError(
                    f"the run of {key} is not from the proof capture commit: recapture"
                )
            captured_at = str(entry.get("capturedAt", ""))
        else:
            source = frame_image_path(root, key)
            if source is None:
                raise ValueError(f"no documentation frame for {key}: capture it first")
            shot = read_shot(root, key) or {}
            if str(shot.get("commit", "")) != proof["captureCommit"]:
                raise ValueError(
                    f"the tracked frame {key} is not from the proof capture commit"
                )
            captured_at = str(
                base_entries.get(str(slot["id"]), {}).get("capturedAt", "")
            )
        write_frame(root, slot, source.read_bytes())
        if pixel_digest(root / STORE_DIR / slot["file"]) != verdict["pixelDigest"]:
            raise ValueError(f"frame {key} differs from its proof pixelDigest")
        return manifest_record(
            root,
            slot,
            {"key": key, "capturedAt": captured_at, "commit": proof["captureCommit"]},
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
    baseline = git_show_json(root, base, MANIFEST_RELPATH)
    if baseline is None:
        raise ValueError(f"base has no store manifest: {base}:{MANIFEST_RELPATH}")
    base_entries = {str(entry["id"]): entry for entry in baseline.get("entries", [])}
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
    manifest = {
        "schema": SCHEMA,
        "generatedAt": baseline.get("generatedAt"),
        "source": baseline.get("source"),
        "label": baseline.get("label"),
        "entries": sorted(records, key=lambda record: record["id"]),
    }
    write_json(root / MANIFEST_RELPATH, manifest)
    changed = sum(1 for verdict in proof["frames"].values() if verdict["changed"])
    print(f"Prepared {len(records)} store frames from proof ({changed} changed)")
    return 0


def gate_issues(changed: Iterable[str]) -> list[str]:
    """Carrier consistency; the proof registers are decided in proof_issues."""
    paths = [path.replace("\\", "/") for path in changed]
    manifest_changed = MANIFEST_RELPATH in paths
    frames_changed = any(
        path.startswith(f"{STORE_DIR}/")
        and not path.startswith(f"{PROOFS_DIR}/")
        and path.endswith(".png")
        for path in paths
    )
    issues: list[str] = []
    if frames_changed and not manifest_changed:
        issues.append("store frames changed without a refreshed manifest")
    if manifest_changed and not frames_changed:
        issues.append("manifest changed without refreshed store frames")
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
        + gate_issues(changed)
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

    commands.add_parser("scenarios", help="list scenario ids needed by the catalog")

    check_parser = commands.add_parser("check", help="validate and apply the PR gate")
    check_parser.add_argument("--base", required=True, help="git ref of the PR base")

    args = parser.parse_args(argv)
    root = repo_root()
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
