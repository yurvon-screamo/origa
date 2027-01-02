"""Workflow wiring check for the Android build retry wrapper.

Every `cargo tauri android build` call in .github/workflows must go
through the wrapper, and each wrapped workflow must keep the number of
calls pinned in WRAPPED_CALLSITES. A bare call, a wrong count or a
missing workflow is a self-test failure.
"""

from __future__ import annotations

from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
WRAPPED_CALLSITES = {
    "_build-tauri.yml": 2,
    "ci.yml": 1,
    "seed-cache.yml": 1,
}
SCRIPT_NAME = "android_build_retry.py"
BUILD_COMMAND = "cargo tauri android build"


def call_error(filename: str, line: str) -> str | None:
    script_at = line.find(SCRIPT_NAME)
    separator_at = line.find(f" -- {BUILD_COMMAND}")
    if script_at < 0 or separator_at < 0 or script_at > separator_at:
        return (
            f"wiring: {filename}: bare build call without the wrapper "
            f"on the same line: {line.strip()}"
        )
    return None


def _count_wrapped(filename: str, errors: list[str]) -> int:
    count = 0
    lines = (WORKFLOWS / filename).read_text(encoding="utf-8").splitlines()
    for line in lines:
        if line.lstrip().startswith("#") or BUILD_COMMAND not in line:
            continue
        count += 1
        if (error := call_error(filename, line)) is not None:
            errors.append(error)
    return count


def check_wiring() -> list[str]:
    errors: list[str] = []
    total = 0
    seen: set[str] = set()
    paths = sorted(WORKFLOWS.glob("*.yml")) + sorted(WORKFLOWS.glob("*.yaml"))
    for path in paths:
        filename = path.name
        seen.add(filename)
        count = _count_wrapped(filename, errors)
        total += count
        expected = WRAPPED_CALLSITES.get(filename)
        if expected is not None and count != expected:
            errors.append(
                f"wiring: {filename}: expected {expected} wrapped build call(s), found {count}"
            )
    for filename in WRAPPED_CALLSITES:
        if filename not in seen:
            errors.append(f"wiring: {filename} not found at {WORKFLOWS / filename}")
    if total != sum(WRAPPED_CALLSITES.values()):
        errors.append(
            f"wiring: expected {sum(WRAPPED_CALLSITES.values())} wrapped build calls in total"
        )
    return errors
