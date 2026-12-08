#!/usr/bin/env python3
"""Decide whether a push delta is light; every unreadable input is full matrix.

The API answers are collected here, not in the workflow: scenarios inject a
`fetch` callable and execute both the glue and the decision. "Now" is the
current tip of the PR base branch, "then" is the base tip at the creation of
the green workflow run — not the stale base.sha from the event payload, the
gate completion time or a rerun start.
"""

from __future__ import annotations

import json
import os
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Mapping
from urllib.request import Request, urlopen

SHA40 = re.compile(r"^[0-9a-f]{40}$")
RUN_ID = re.compile(r"/actions/runs/(\d+)")
GATE_NAME = "CI Gate"


@dataclass(frozen=True)
class PushFacts:
    before: str = ""
    after: str = ""
    changed_count: str = ""
    tests_count: str = ""
    gate_conclusion: str = ""
    base_at_start: str = ""
    base_now: str = ""
    history_behind: str = ""
    gate_error: bool = False
    base_error: bool = False
    history_error: bool = False


def decide(f: PushFacts) -> tuple[bool, str]:
    """Return (light, reason); the first failed guard wins, empty = light."""
    checks = (
        (
            not all(SHA40.match(value) for value in (f.before, f.after)),
            "event sha is missing or malformed",
        ),
        (
            f.changed_count in ("", "0") or f.changed_count != f.tests_count,
            "delta is empty or not all tests",
        ),
        (f.gate_error, "CI Gate read failed"),
        (f.gate_conclusion != "success", "CI Gate on before is not green"),
        (f.base_error, "base tip read failed"),
        (not f.base_at_start, "base tip at the run creation is missing"),
        (not f.base_now, "current base tip is missing"),
        (f.base_at_start != f.base_now, "base moved after the green run creation"),
        (f.history_error, "history compare failed"),
        (f.history_behind != "0", "history rewritten"),
    )
    reason = next((text for failed, text in checks if failed), "")
    return not reason, reason or "test-only delta after a green head"


def latest_gate(check_runs: Mapping) -> Mapping:
    gates = [
        run
        for run in check_runs.get("check_runs", [])
        if run.get("name") == GATE_NAME and run.get("status") == "completed"
    ]
    return max(gates, key=lambda run: run.get("completed_at") or "", default={})


def collect(
    inputs: Mapping[str, str], fetch: Callable[[str], object]
) -> tuple[PushFacts, list[str]]:
    """Fetch the five answers and turn them into facts; never guess on error."""
    repo = inputs["repo"]
    base_ref = inputs["base_ref"]
    before = inputs["before"]
    after = inputs["after"]
    errors: list[str] = []
    gate_error = base_error = history_error = False

    def call(path: str) -> object | None:
        try:
            return fetch(path)
        except Exception as exc:  # unreadable answer is a full matrix, never a skip
            errors.append(f"{path}: {exc}")
            return None

    runs = call(f"/repos/{repo}/commits/{before}/check-runs?per_page=100")
    gate = latest_gate(runs) if isinstance(runs, Mapping) else {}
    gate_error = not gate
    if gate_error:
        errors.append("no completed CI Gate on before")
    conclusion = str(gate.get("conclusion") or "")
    match = RUN_ID.search(str(gate.get("details_url") or ""))
    run_id = match.group(1) if match else ""

    started = ""
    if run_id:
        run = call(f"/repos/{repo}/actions/runs/{run_id}")
        if isinstance(run, Mapping):
            # On rerun run_started_at moves, while the merge commit was
            # built at creation time — created_at is the base moment.
            started = str(run.get("created_at") or run.get("run_started_at") or "")
    base_at_start = ""
    if started:
        commits = call(
            f"/repos/{repo}/commits?sha={base_ref}&until={started}&per_page=1"
        )
        if isinstance(commits, list) and commits:
            base_at_start = str(commits[0].get("sha") or "")
    ref = call(f"/repos/{repo}/git/ref/heads/{base_ref}")
    base_now = ""
    if isinstance(ref, Mapping):
        base_now = str((ref.get("object") or {}).get("sha") or "")
    if not (started and base_at_start and base_now):
        base_error = True
        errors.append("base tip at run creation or current base tip unreadable")

    comparison = call(f"/repos/{repo}/compare/{before}...{after}")
    behind = ""
    if isinstance(comparison, Mapping):
        behind = str(comparison.get("behind_by", ""))
    history_error = not behind
    if history_error:
        errors.append("history compare unreadable")

    facts = PushFacts(
        before=before,
        after=after,
        changed_count=inputs["changed_count"],
        tests_count=inputs["tests_count"],
        gate_conclusion=conclusion,
        base_at_start=base_at_start,
        base_now=base_now,
        history_behind=behind,
        gate_error=gate_error,
        base_error=base_error,
        history_error=history_error,
    )
    return facts, errors


def api_get(path: str) -> object:
    token = os.environ.get("GH_TOKEN", "")
    request = Request(
        f"https://api.github.com{path}",
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": "origa-ci-push-delta",
        },
    )
    with urlopen(request, timeout=30) as response:
        return json.load(response)


def run(
    inputs: Mapping[str, str],
    output: str,
    fetch: Callable[[str], object],
    log: Callable[[str], None],
) -> bool:
    facts, errors = collect(inputs, fetch)
    for error in errors:
        log(f"::warning::push delta: {error}")
    light, reason = decide(facts)
    if output:
        with Path(output).open("a", encoding="utf-8") as stream:
            stream.write(f"tests_only={'true' if light else 'false'}\n")
    log(f"push delta: {reason}")
    return light


def inputs_from_env(env: Mapping[str, str]) -> dict[str, str]:
    return {
        "repo": env.get("GITHUB_REPOSITORY", ""),
        "base_ref": env.get("BASE_REF", ""),
        "before": env.get("BEFORE", ""),
        "after": env.get("AFTER", ""),
        "changed_count": env.get("PUSH_CHANGED_COUNT", ""),
        "tests_count": env.get("PUSH_TESTS_COUNT", ""),
    }


def main() -> int:
    inputs = inputs_from_env(os.environ)

    def log(message: str) -> None:
        print(message, file=sys.stderr)

    run(inputs, os.getenv("GITHUB_OUTPUT", ""), api_get, log)
    return 0


if __name__ == "__main__":
    sys.exit(main())
