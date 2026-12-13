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


def git_show_bytes(root: Path, ref: str, relpath: str) -> bytes | None:
    """Read any file from a ref; only an absent file is None.

    Binary frames go through here so an unchanged slot can be restored from
    the base byte-for-byte instead of being re-encoded by the harness.
    """
    probe = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--verify", ref],
        capture_output=True,
    )
    if probe.returncode != 0:
        raise subprocess.CalledProcessError(
            probe.returncode, ["git", "rev-parse", "--verify", ref]
        )
    present = subprocess.run(
        ["git", "-C", str(root), "cat-file", "-e", f"{ref}:{relpath}"],
        capture_output=True,
    )
    if present.returncode != 0:
        return None
    result = subprocess.run(
        ["git", "-C", str(root), "show", f"{ref}:{relpath}"],
        capture_output=True,
        check=True,
    )
    return result.stdout


def object_present(root: Path, commit: str) -> bool:
    """Whether a commit object exists in this checkout (ancestry-free)."""
    result = subprocess.run(
        ["git", "-C", str(root), "cat-file", "-e", f"{commit}^{{commit}}"],
        capture_output=True,
    )
    return result.returncode == 0


def git_show_text(root: Path, ref: str, relpath: str) -> str | None:
    """Read a text file from a ref; only an absent file is None."""
    data = git_show_bytes(root, ref, relpath)
    return None if data is None else data.decode("utf-8")


def diff_paths_between(root: Path, anchor: str, head: str = "HEAD") -> set[str]:
    """Paths differing between two trees, renames counted by both names.

    Two-tree diff on purpose: a squash-merged capture commit need not be an
    ancestor of HEAD, so the merge-base range forms used elsewhere would
    silently miss the comparison.
    """
    raw = git(root, "diff", "--name-status", "-z", "--find-renames", anchor, head)
    if not raw:
        return set()
    tokens = raw.split("\0")
    paths: set[str] = set()
    index = 0
    while index < len(tokens):
        status = tokens[index]
        index += 1
        if not status:
            continue
        if status[0] in ("R", "C"):
            paths.add(tokens[index])
            paths.add(tokens[index + 1])
            index += 2
        else:
            paths.add(tokens[index])
            index += 1
    return paths


def git_show_json(root: Path, ref: str, relpath: str) -> dict | None:
    """Read a JSON file from a ref; only an absent file is None.

    Any other git failure (bad ref, broken object database) must fail the
    gate instead of silently disabling the refresh check.
    """
    probe = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--verify", ref],
        capture_output=True,
    )
    if probe.returncode != 0:
        raise subprocess.CalledProcessError(
            probe.returncode, ["git", "rev-parse", "--verify", ref]
        )
    present = subprocess.run(
        ["git", "-C", str(root), "cat-file", "-e", f"{ref}:{relpath}"],
        capture_output=True,
    )
    if present.returncode != 0:
        return None
    command = ["git", "-C", str(root), "show", f"{ref}:{relpath}"]
    result = subprocess.run(command, capture_output=True, text=True, check=True)
    return json.loads(result.stdout)
