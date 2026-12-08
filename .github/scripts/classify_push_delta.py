#!/usr/bin/env python3
"""Decide whether a push delta is light; every unreadable input is full matrix.

The workflow collects the API answers into env vars, this module owns the
decision. Keeping the predicates here makes them executable in the
structural check instead of a string-matching contract over a bash script.
"""

from __future__ import annotations

import os
import re
import sys
from dataclasses import dataclass
from pathlib import Path

SHA40 = re.compile(r"^[0-9a-f]{40}$")


@dataclass(frozen=True)
class PushFacts:
    before: str = ""
    after: str = ""
    base_sha: str = ""
    changed_count: str = ""
    tests_count: str = ""
    gate_conclusion: str = ""
    gate_at: str = ""
    base_at_gate: str = ""
    history_behind: str = ""
    gate_error: bool = False
    base_error: bool = False
    history_error: bool = False


def decide(f: PushFacts) -> tuple[bool, str]:
    """Return (light, reason); the first failed guard wins, empty = light."""
    checks = (
        (
            not all(SHA40.match(value) for value in (f.before, f.after, f.base_sha)),
            "event sha is missing or malformed",
        ),
        (
            f.changed_count in ("", "0") or f.changed_count != f.tests_count,
            "delta is empty or not all tests",
        ),
        (f.gate_error, "CI Gate read failed"),
        (f.gate_conclusion != "success", "CI Gate on before is not green"),
        (not f.gate_at, "green CI Gate has no completion time"),
        (f.base_error, "base tip at the green run is unreadable"),
        (not f.base_at_gate, "base tip at the green run is missing"),
        (f.base_at_gate != f.base_sha, "base moved since the green run"),
        (f.history_error, "history compare failed"),
        (f.history_behind != "0", "history rewritten"),
    )
    reason = next((text for failed, text in checks if failed), "")
    return not reason, reason or "test-only delta after a green head"


def from_env() -> PushFacts:
    return PushFacts(
        before=os.getenv("BEFORE", ""),
        after=os.getenv("AFTER", ""),
        base_sha=os.getenv("BASE_SHA", ""),
        changed_count=os.getenv("PUSH_CHANGED_COUNT", ""),
        tests_count=os.getenv("PUSH_TESTS_COUNT", ""),
        gate_conclusion=os.getenv("GATE_CONCLUSION", ""),
        gate_at=os.getenv("GATE_AT", ""),
        base_at_gate=os.getenv("BASE_AT_GATE", ""),
        history_behind=os.getenv("HISTORY_BEHIND", ""),
        gate_error=os.getenv("GATE_ERROR", "") == "true",
        base_error=os.getenv("BASE_ERROR", "") == "true",
        history_error=os.getenv("HISTORY_ERROR", "") == "true",
    )


def main() -> int:
    light, reason = decide(from_env())
    output = os.getenv("GITHUB_OUTPUT")
    if output:
        with Path(output).open("a", encoding="utf-8") as stream:
            stream.write(f"tests_only={'true' if light else 'false'}\n")
    print(f"push delta: {reason}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
