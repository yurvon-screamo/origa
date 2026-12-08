"""Read-only git facts for the store screenshot gate (task #1778)."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path


def git(root: Path, *args: str) -> str:
    """A read-only git call in the repository."""
    result = subprocess.run(
        ["git", "-C", str(root), *args],
        capture_output=True,
        text=True,
        check=True,
    )
    return result.stdout.strip()


def head_commit(root: Path) -> str:
    return git(root, "rev-parse", "HEAD")


def git_show_json(root: Path, ref: str, relpath: str) -> dict | None:
    """Read a JSON file from a ref; only an absent file is None.

    Any other git failure (bad ref, broken object database) must fail the
    gate instead of silently disabling the refresh check.
    """
    command = ["git", "-C", str(root), "show", f"{ref}:{relpath}"]
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        absent = (
            "does not exist" in result.stderr
            or "exists on disk" in result.stderr
            or "fatal: invalid object name" in result.stderr
        )
        if absent:
            return None
        raise subprocess.CalledProcessError(
            result.returncode, command, stderr=result.stderr
        )
    return json.loads(result.stdout)
