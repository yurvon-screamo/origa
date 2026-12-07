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


def is_ancestor(root: Path, commit: str) -> bool:
    """Whether a captured commit belongs to this tree's history."""
    result = subprocess.run(
        ["git", "-C", str(root), "merge-base", "--is-ancestor", commit, "HEAD"],
        capture_output=True,
    )
    return result.returncode == 0


def git_show_json(root: Path, ref: str, relpath: str) -> dict | None:
    """Read a JSON file from a ref; absent file is None."""
    result = subprocess.run(
        ["git", "-C", str(root), "show", f"{ref}:{relpath}"],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        return None
    return json.loads(result.stdout)
