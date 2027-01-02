"""Rebuilding the pre-parsed blobs of the CDN corpus.

Runs the `utils` builders through cargo before the manifest hashes the
blobs. Every builder skips the blobs whose header is still fresh, so a
routine deploy pays only for what changed; a failing builder ends the
deploy.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path


def run_utils_builder(project_root: Path, command: str) -> None:
    """`cargo run -p utils -- <command>`; its output is echoed, a failure exits."""
    result = subprocess.run(
        ["cargo", "run", "-p", "utils", "--", command],
        capture_output=True,
        text=True,
        cwd=str(project_root),
        check=False,
    )
    for line in result.stdout.strip().splitlines():
        print(f"  {line}")
    if result.returncode != 0:
        print(f"  {command} FAILED: {result.stderr}", file=sys.stderr)
        sys.exit(1)


def regenerate_rkyv_blobs(project_root: Path) -> None:
    """Rebuild rkyv blobs whose sources changed; fail the deploy on error."""
    run_utils_builder(project_root, "build-cdn-rkyv")


def regenerate_precompute_blobs(project_root: Path) -> None:
    """Rebuild the #521 tokenization precompute blobs (grammar + phrases).

    A full rebuild takes ~80s for the 156k phrase dataset (native lindera).
    """
    for command in ("build-grammar-precompute", "build-phrase-precompute"):
        run_utils_builder(project_root, command)
