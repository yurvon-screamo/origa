"""Read the PR-level store screenshot proof produced by the harness.

The proof lives in ``docs/store-screenshots/proofs/issue-<task>.json``. It
attests which frames a capture actually changed; the gate uses those verdicts
to decide which slots must be refreshed. A damaged proof is a loud failure —
an empty verdict must never look like an honest "nothing changed".

Schema 2 (task #2834) carries the verdict per frame: each frame names its
own capture/base commits and the pixel digest of the frame at its base, so
a proof survives the master moving between capture rounds. Compaction (task #3324): ``prepare`` deletes the proof files whose every
verdict is superseded — another file holds a later verdict for the same
frame — because the reproducibility anchor of a frame is its latest
verdict across all files. Legacy schema 1
proofs normalize into the same per-frame shape on read (top-level commits
fan out to every verdict; ``basePixelDigest`` stays ``None`` until the gate
computes it from the base tree).
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from pathlib import Path
from typing import Final

from _store_screenshots_deletion import PROOFS_DIR

COMMIT_RE: Final[re.Pattern[str]] = re.compile(r"^[0-9a-f]{40}$")
DIGEST_RE: Final[re.Pattern[str]] = re.compile(r"^[0-9a-f]{64}$")
SCOPES: Final[tuple[str, ...]] = ("full", "partial")


def proof_relpath(task: str | int, suffix: int | None = None) -> str:
    """Proof path by task number, never by date (docs-hygiene forbids dates)."""
    name = f"issue-{task}"
    if suffix is not None:
        name = f"{name}-{suffix}"
    return f"docs/store-screenshots/proofs/{name}.json"


def verdict_anchor_key(verdict: dict, proof: dict, relpath: str) -> tuple[str, str, str]:
    """Order key of a frame verdict: capturedAt, captureCommit, then path.

    ``slot_anchor`` and compaction share this key, so what compaction keeps
    is exactly the file the anchor resolution would pick.
    """
    return (
        str(verdict.get("capturedAt") or proof.get("capturedAt", "")),
        str(verdict.get("captureCommit") or proof.get("captureCommit", "")),
        relpath,
    )


def redundant_proofs(root: Path) -> list[Path]:
    """Proof files whose no verdict is the anchor of its frame.

    Damaged files are a loud error (they are read through ``read_proof_file``);
    the result is sorted by path so the output is stable.
    """
    directory = root / PROOFS_DIR
    if not directory.is_dir():
        return []
    records = [
        (path.name, read_proof_file(path))
        for path in sorted(directory.glob("*.json"))
    ]
    latest: dict[str, tuple[str, str, str]] = {}
    for name, proof in records:
        if proof is None:
            continue
        for frame, verdict in proof["frames"].items():
            key = verdict_anchor_key(verdict, proof, name)
            if frame not in latest or key > latest[frame]:
                latest[frame] = key
    keep = {key[2] for key in latest.values()}
    return [directory / name for name, _ in records if name not in keep]


def _is_commit(value: object) -> bool:
    return isinstance(value, str) and bool(COMMIT_RE.fullmatch(value))


def _is_digest(value: object) -> bool:
    return isinstance(value, str) and bool(DIGEST_RE.fullmatch(value))


def _schema2_verdict_ok(key: str, verdict: object) -> bool:
    if "--" not in key or not isinstance(verdict, dict):
        return False
    if not isinstance(verdict.get("changed"), bool):
        return False
    if not _is_digest(verdict.get("pixelDigest")):
        return False
    if not _is_digest(verdict.get("basePixelDigest")):
        return False
    if not _is_commit(verdict.get("captureCommit")):
        return False
    if not _is_commit(verdict.get("baseCommit")):
        return False
    captured_at = verdict.get("capturedAt")
    return isinstance(captured_at, str) and bool(captured_at)


def _normalize_schema2(payload: dict, path: Path) -> dict:
    frames = payload.get("frames")
    if not isinstance(frames, dict):
        raise ValueError(f"invalid proof: {path}")
    captured_at = payload.get("capturedAt")
    if not isinstance(captured_at, str) or not captured_at:
        raise ValueError(f"invalid proof: {path}")
    for key, verdict in frames.items():
        if not _schema2_verdict_ok(key, verdict):
            raise ValueError(f"invalid proof frame {key}: {path}")
    return {**payload, "sourceSchema": 2}


def _normalize_schema1(payload: dict, path: Path) -> dict:
    frames = payload.get("frames")
    capture = payload.get("captureCommit")
    base = payload.get("baseCommit")
    captured_at = payload.get("capturedAt")
    if (
        not _is_commit(capture)
        or not _is_commit(base)
        or not isinstance(captured_at, str)
        or not captured_at
        or not isinstance(frames, dict)
    ):
        raise ValueError(f"invalid proof: {path}")
    normalized: dict[str, dict] = {}
    for key, verdict in frames.items():
        if (
            "--" not in key
            or not isinstance(verdict, dict)
            or not isinstance(verdict.get("changed"), bool)
            or not _is_digest(verdict.get("pixelDigest"))
        ):
            raise ValueError(f"invalid proof frame {key}: {path}")
        normalized[key] = {
            "changed": verdict["changed"],
            "pixelDigest": verdict["pixelDigest"],
            # Resolved by the gate from the base tree (see task #2834).
            "basePixelDigest": None,
            "captureCommit": capture,
            "baseCommit": base,
            "capturedAt": captured_at,
        }
    return {
        "schema": 2,
        "sourceSchema": 1,
        "scope": payload["scope"],
        "capturedAt": captured_at,
        "captureCommit": capture,
        "baseCommit": base,
        "frames": normalized,
    }


def read_proof_file(path: Path) -> dict | None:
    """Read and validate a proof file; only an absent file is None.

    Both schema 1 and schema 2 files return the normalized schema 2 shape;
    schema 1 files additionally keep their top-level commits under
    ``captureCommit``/``baseCommit`` for the empty-frames legacy check.
    """
    try:
        payload = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None
    if not isinstance(payload, dict):
        raise ValueError(f"invalid proof: {path}")
    if payload.get("scope") not in SCOPES:
        raise ValueError(f"invalid proof: {path}")
    if payload.get("schema") == 2:
        return _normalize_schema2(payload, path)
    if payload.get("schema") == 1:
        return _normalize_schema1(payload, path)
    raise ValueError(f"invalid proof: {path}")
