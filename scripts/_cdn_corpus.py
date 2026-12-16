"""Local CDN corpus root resolver (shared by content-maintenance scripts).

The corpus is machine-local state outside the repository: canonical path is
``$ORIGA_CDN_DIR``, falling back to ``~/origa-cdn``. One seed per machine —
every checkout and worktree on it sees the same corpus. Mirrors
``origa/src/corpus.rs`` (the contract's source of truth); keep in sync.
"""

from __future__ import annotations

import os
from pathlib import Path


def corpus_dir() -> Path:
    """Local CDN corpus root: ``$ORIGA_CDN_DIR`` or ``~/origa-cdn``.

    An empty value counts as unset at each level (ADR-024). A set-but-empty
    ``HOME``/``USERPROFILE`` also suppresses the pwd fallback: ``Path.home()``
    is reached only when both are unset, because with a set-but-empty ``HOME``
    it resolves to ``/`` on POSIX. A set-but-empty level with no non-empty
    home falls back to the relative ``origa-cdn`` like the Rust canon.

    One deliberate divergence from the Rust canon: when both ``HOME`` and
    ``USERPROFILE`` are unset, this mirror returns ``Path.home()`` (the
    pwd database home) where the Rust resolver falls back to the relative
    path. The pwd fallback is kept and pinned by
    ``test_missing_home_falls_back_to_user_home``; it is unreachable with
    a set-but-empty variable, so the ADR-024 cells agree.
    """
    env_dir = os.environ.get("ORIGA_CDN_DIR")
    if env_dir:
        return Path(env_dir)
    home = os.environ.get("HOME")
    userprofile = os.environ.get("USERPROFILE")
    for value in (home, userprofile):
        if value:
            return Path(value) / "origa-cdn"
    if home is not None or userprofile is not None:
        return Path("origa-cdn")
    return Path.home() / "origa-cdn"
