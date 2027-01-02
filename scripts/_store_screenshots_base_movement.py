"""Base movement: did the pixels under a proof verdict move?

A verdict binds pixels at its base commit. When the base ref's bytes
for a frame change (or only restamp: new bytes, same pixels), the
verdict is judged against the new base instead of the old one. These
helpers are the pixel comparisons both the proof gate and the
unchanged-slot checks share.
"""

from __future__ import annotations

import subprocess
from pathlib import Path
from typing import Iterable

from _store_screenshots_deletion import FEATURES_RELPATH
from _store_screenshots_frames import frame_relpath
from _store_screenshots_git import git, git_show_bytes
from _store_screenshots_png import EMPTY_DIGEST, pixel_digest_bytes


def _diff_paths(
    root: Path, revision_range: str, diff_filter: str | None = None
) -> list[str]:
    """Paths of a git diff, optionally filtered by status."""
    command = ["diff", "--name-only"]
    if diff_filter:
        command.append(diff_filter)
    command.append(revision_range)
    return [line for line in git(root, *command).splitlines() if line]


def _base_moved_paths(root: Path, proof: dict, base: str) -> set[str]:
    """Carrier paths changed between the proof base and the current base."""
    try:
        git(root, "cat-file", "-e", proof["baseCommit"] + "^{commit}")
    except subprocess.CalledProcessError as error:
        raise ValueError(
            f"proof baseCommit is not in this checkout: {proof['baseCommit']}"
        ) from error
    return set(_diff_paths(root, f"{proof['baseCommit']}..{base}"))


def _pixels_digest_at(root: Path, ref: str, relpaths: Iterable[str]) -> str | None:
    """Pixel digest of the first present carrier at `ref`; None if absent."""
    for relpath in relpaths:
        data = git_show_bytes(root, ref, relpath)
        if data is not None:
            return pixel_digest_bytes(data)
    return None


def _verdict_base_digest(root: Path, verdict: dict, key: str) -> str:
    """Pixels of the frame at the verdict's base commit.

    Schema 2 verdicts carry the digest; normalized schema 1 verdicts leave
    it unresolved and the gate computes it from the base tree (task #2834).
    A frame absent at the base (a new frame) digests as empty bytes.
    """
    digest = verdict.get("basePixelDigest")
    if digest:
        return str(digest)
    relpath = frame_relpath(root, key)
    legacy = f"docs/ui-screenshots/images/{Path(relpath).name}"
    found = _pixels_digest_at(root, str(verdict["baseCommit"]), (relpath, legacy))
    return found if found is not None else EMPTY_DIGEST


def _base_pixels_moved(
    root: Path,
    base: str,
    verdict: dict,
    key: str,
    relpaths: Iterable[str] | None = None,
) -> bool:
    """Whether the base ref's pixels for this frame left the verdict behind.

    A restamp (new bytes, same pixels) is not a move: only a pixel-digest
    change against `basePixelDigest` kills the verdict.
    """
    if relpaths is None:
        relpath = frame_relpath(root, key)
        relpaths = (relpath, f"docs/ui-screenshots/images/{Path(relpath).name}")
    now = _pixels_digest_at(root, base, tuple(relpaths))
    if now is None:
        return False
    return now != _verdict_base_digest(root, verdict, key)


def _master_restamped(root: Path, base: str, verdict: dict, relpath: str) -> bool:
    """Whether master bytes moved between the verdict base and `base`.

    The unchanged-verdict tolerance applies only to this case: master
    restamped the carrier (new bytes, same pixels). A branch-side restamp
    of an unchanged frame stays a US-17 finding ("differs from base") —
    unless master restamped the same carrier too, which this fact cannot
    distinguish from the branch restamp alone (declared remainder;
    pixels are still verified against verdict and base). The case arises
    in CI not only after a binary conflict resolved to the branch: it
    also fires for any unchanged frame whose carrier master restamped
    between the verdict base and the current base, including a
    deliberately older verdict base such as the mobile-short verdicts of
    uwuwu#2649 (baseCommit `0dc9989b6b`, PR base `19acb3cb8c`; only a
    source-digest restamp, uwuwu#2835, between them).
    Firing is not permission: choosing an old verdict base to mask a
    branch restamp is the rejected two-step (uwuwu#2862); without a
    master byte move a branch restamp stays a US-17 finding.
    """
    candidates = [relpath]
    if relpath.startswith(FEATURES_RELPATH):
        candidates.append(f"docs/ui-screenshots/images/{Path(relpath).name}")
    for candidate in candidates:
        before = git_show_bytes(root, str(verdict["baseCommit"]), candidate)
        now = git_show_bytes(root, base, candidate)
        if before is not None and now is not None:
            return before != now
    return False


def _same_as_base(root: Path, base: str, relpath: str, current: Path) -> bool:
    before = git_show_bytes(root, base, relpath)
    if before is None and relpath.startswith(f"{FEATURES_RELPATH}/"):
        # Bases predating the documentation contour (uwuwu#1844) keep the
        # tracked frame at the legacy images path; a pure move is unchanged.
        before = git_show_bytes(
            root, base, f"docs/ui-screenshots/images/{Path(relpath).name}"
        )
    return before is not None and current.is_file() and current.read_bytes() == before
