"""Prepare and guard the store screenshot folder (task #1778, ADR-067/068/089).

The folder holds baseline frames for store listing preparation and PR diffs.
Published assets keep living in the CDN under ``docs/media/store-assets.json``
(ADR-068). This script owns the local carrier and its proof:

    python scripts/store_screenshots.py prepare [--run DIR]
    python scripts/store_screenshots.py validate
    python scripts/store_screenshots.py check --base origin/master

``prepare`` copies one frame per catalog slot from a shots run (or from the
tracked baseline frames) into ``docs/store-screenshots/<store>/`` and writes
the manifest. ``validate`` checks that files, manifest and registry agree and
that no frame is a copy of a legacy CDN asset. ``check`` adds the PR gate:
a change to the UI must refresh the frames and the manifest in the same
change set. Any path under ``origa_ui/`` that can alter pixels is a UI
change; non-visual files are listed explicitly in the contract module.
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

from _store_screenshots_contract import (
    BASE_IMAGES_RELPATH,
    CATALOG_RELPATH,
    MANIFEST_RELPATH,
    SCHEMA,
    SHOT_REGISTRY_RELPATH,
    STORE_DIR,
    is_ui_change,
    load_catalog,
    png_size,
    read_json,
    refresh_issues,
    sha256_of,
    validate,
    write_json,
)
from _store_screenshots_git import head_commit
from _store_screenshots_png import read_proof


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


def prepare(root: Path, run_dirs: Sequence[Path] | None) -> int:
    """Lay out one baseline frame per catalog slot and write the manifest."""
    catalog = load_catalog(root)
    head = head_commit(root)
    run, label = run_entries(run_dirs) if run_dirs else ({}, "repo-baseline")
    if run_dirs and not run:
        raise ValueError(
            "--run needs at least one manifest.*.json in the given directories"
        )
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
            source = root / BASE_IMAGES_RELPATH / f"{key}.png"
            shot = read_json(root / SHOT_REGISTRY_RELPATH / f"{key}.json")
            captured_at = str(shot.get("capturedAt", ""))
            commit = str(shot.get("commit", ""))
        target = root / STORE_DIR / slot["file"]
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(source.read_bytes())
        width, height = png_size(target)
        stamp = read_proof(target)
        records.append(
            {
                "id": slot["id"],
                "store": slot["store"],
                "file": slot["file"],
                "sha256": sha256_of(target),
                "bytes": target.stat().st_size,
                "width": width,
                "height": height,
                "frame": key,
                "viewport": slot["viewport"],
                "locale": slot["locale"],
                "channel": slot["channel"],
                "proof": "stamped" if stamp is not None else "registry-only",
                "capturedAt": captured_at,
                "commit": commit,
            }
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


def gate_issues(changed: Iterable[str]) -> list[str]:
    """Pure PR verdict: a UI change must refresh both frames and manifest."""
    paths = [path.replace("\\", "/") for path in changed]
    ui_changed = any(is_ui_change(path) for path in paths)
    manifest_changed = MANIFEST_RELPATH in paths
    frames_changed = any(
        path.startswith(f"{STORE_DIR}/") and path.endswith(".png") for path in paths
    )
    catalog_changed = CATALOG_RELPATH in paths

    issues: list[str] = []
    if ui_changed and not manifest_changed:
        issues.append("UI code changed without a store manifest refresh")
    if ui_changed and not frames_changed:
        issues.append("UI code changed without refreshed store frames")
    if frames_changed and not manifest_changed:
        issues.append("store frames changed without a refreshed manifest")
    if manifest_changed and not frames_changed:
        issues.append("manifest changed without refreshed store frames")
    if catalog_changed and not manifest_changed:
        issues.append("catalog changed without a refreshed manifest")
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


def check(root: Path, base: str) -> list[str]:
    """Validate the carrier and apply the PR gate to the change set."""
    changed = changed_since(root, base)
    return validate(root) + gate_issues(changed) + refresh_issues(root, base, changed)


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
