"""Read the PR-level store screenshot proof produced by the harness.

The proof lives in ``docs/store-screenshots/proofs/issue-<task>.json``. It
attests which frames a capture actually changed; the gate uses those verdicts
to decide which slots must be refreshed. A damaged proof is a loud failure —
an empty verdict must never look like an honest "nothing changed".
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Final

COMMIT_RE: Final[re.Pattern[str]] = re.compile(r"^[0-9a-f]{40}$")
DIGEST_RE: Final[re.Pattern[str]] = re.compile(r"^[0-9a-f]{64}$")
SCOPES: Final[tuple[str, ...]] = ("full", "partial")


def proof_relpath(task: str | int, suffix: int | None = None) -> str:
    """Proof path by task number, never by date (docs-hygiene forbids dates)."""
    name = f"issue-{task}"
    if suffix is not None:
        name = f"{name}-{suffix}"
    return f"docs/store-screenshots/proofs/{name}.json"


def read_proof_file(path: Path) -> dict | None:
    """Read and validate a proof file; only an absent file is None."""
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None
    if not isinstance(payload, dict):
        raise ValueError(f"invalid proof: {path}")
    scope = payload.get("scope")
    frames = payload.get("frames")
    if (
        payload.get("schema") != 1
        or scope not in SCOPES
        or not isinstance(payload.get("captureCommit"), str)
        or not COMMIT_RE.fullmatch(payload["captureCommit"])
        or not isinstance(payload.get("baseCommit"), str)
        or not COMMIT_RE.fullmatch(payload["baseCommit"])
        or not isinstance(payload.get("capturedAt"), str)
        or not payload["capturedAt"]
        or not isinstance(frames, dict)
    ):
        raise ValueError(f"invalid proof: {path}")
    for key, verdict in frames.items():
        if (
            "--" not in key
            or not isinstance(verdict, dict)
            or not isinstance(verdict.get("changed"), bool)
            or not isinstance(verdict.get("pixelDigest"), str)
            or not DIGEST_RE.fullmatch(verdict["pixelDigest"])
        ):
            raise ValueError(f"invalid proof frame {key}: {path}")
    return payload


def proof_frame_key(entry: dict) -> str:
    """Frame key shared with the shots registry and the TS proof writer."""
    return "{}--{}--{}--{}".format(
        entry["scenario"], entry["screen"], entry["viewport"], entry["locale"]
    )
