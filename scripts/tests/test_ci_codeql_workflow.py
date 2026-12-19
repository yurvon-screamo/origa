"""Contract pin for the advanced-setup CodeQL workflow (origa#2819).

Policy: CodeQL runs only on a schedule (and by manual dispatch), never on a
push or a pull request — the per-PR/push analyses of the former default
setup burned about 1 530 billed minutes a day (uwuwu#2815). The workflow
text is the only executable statement the repo makes about that policy, so
these pins read ``.github/workflows/codeql.yml`` and assert:

1. triggers are exactly ``schedule`` + ``workflow_dispatch`` — no push or
   pull_request event can quietly reintroduce per-change analyses;
2. the schedule has the two weekly ticks (Tue/Fri 05:42 UTC);
3. the matrix covers the same five languages as the former default-setup
   analyses and compiled languages stay on ``build-mode: none`` — autobuild
   would pull a full cargo/c-cpp build into every weekly run;
4. the analyze step keeps ``category: /language:<lang>`` so per-language
   alert history does not split;
5. the CodeQL actions stay pinned by commit SHA, the job keeps
   ``security-events: write`` to upload SARIF, and ``concurrency`` does not
   cancel an in-flight analysis.

The mutation cases write a drifted copy of the workflow to ``tmp_path`` and
assert the checker flags it; the live-tree pin reads the committed file.
Pure file reads, no network.
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest
import yaml

_REPO_ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS_DIR = _REPO_ROOT / ".github" / "workflows"
CODEQL_FILE = WORKFLOWS_DIR / "codeql.yml"

JOB_NAME = "analyze"
ALLOWED_TRIGGERS = frozenset({"schedule", "workflow_dispatch"})
EXPECTED_CRONS = ("42 5 * * 2", "42 5 * * 5")
EXPECTED_LANGUAGES = (
    "rust",
    "javascript-typescript",
    "python",
    "c-cpp",
    "actions",
)
COMPILED_LANGUAGES = frozenset({"rust", "c-cpp"})
SHA_PIN_RE = re.compile(r"^[0-9a-f]{40}$")

EXPECTED_CATEGORY = "/language:${{ matrix.language }}"
INIT_WITH = {
    "languages": "${{ matrix.language }}",
    "build-mode": "${{ matrix.build-mode }}",
}


def _triggers(doc: dict) -> object:
    # PyYAML's YAML 1.1 loader parses the bare ``on:`` key as boolean True.
    if "on" in doc:
        return doc["on"]
    if True in doc:
        return doc[True]
    return None


def _trigger_violations(doc: dict) -> list[str]:
    triggers = _triggers(doc)
    if not isinstance(triggers, dict):
        return ["triggers: `on:` block is missing or not a mapping"]
    violations: list[str] = []
    extra = sorted(str(name) for name in triggers if name not in ALLOWED_TRIGGERS)
    if extra:
        violations.append(
            "triggers: push/pull_request trigger(s) are back: " + ", ".join(extra)
        )
    missing = sorted(ALLOWED_TRIGGERS - set(triggers))
    if missing:
        violations.append("triggers: missing trigger(s): " + ", ".join(missing))
    schedule = triggers.get("schedule")
    crons = (
        sorted(
            str(entry.get("cron"))
            for entry in schedule
            if isinstance(entry, dict) and entry.get("cron")
        )
        if isinstance(schedule, list)
        else []
    )
    if tuple(crons) != EXPECTED_CRONS:
        violations.append(
            f"triggers.schedule: crons drifted: {crons!r} != {list(EXPECTED_CRONS)!r}"
        )
    return violations


def _concurrency_violations(doc: dict) -> list[str]:
    concurrency = doc.get("concurrency")
    if not isinstance(concurrency, dict) or not concurrency.get("group"):
        return ["concurrency: group is missing — overlapping runs would collide"]
    if concurrency.get("cancel-in-progress") is True:
        return [
            "concurrency: cancel-in-progress must stay off — a manual dispatch "
            "must not cancel the scheduled analysis"
        ]
    return []


def _matrix_entries(job: dict) -> list[dict]:
    strategy = job.get("strategy")
    matrix = strategy.get("matrix") if isinstance(strategy, dict) else None
    include = matrix.get("include") if isinstance(matrix, dict) else None
    if not isinstance(include, list):
        return []
    return [entry for entry in include if isinstance(entry, dict)]


def _action_step(steps: list, action: str) -> dict | None:
    prefix = f"github/codeql-action/{action}@"
    matches = [
        step
        for step in steps
        if isinstance(step, dict) and str(step.get("uses", "")).startswith(prefix)
    ]
    return matches[0] if len(matches) == 1 else None


def _step_violations(job: dict) -> list[str]:
    steps = job.get("steps")
    if not isinstance(steps, list):
        return ["jobs.analyze.steps: steps are missing"]
    violations: list[str] = []
    expected_with = {"init": INIT_WITH, "analyze": {"category": EXPECTED_CATEGORY}}
    for action, expected in expected_with.items():
        step = _action_step(steps, action)
        if step is None:
            violations.append(
                f"github/codeql-action/{action}: expected exactly one step"
            )
            continue
        ref = str(step.get("uses", "")).rsplit("@", 1)[-1]
        if not SHA_PIN_RE.fullmatch(ref):
            violations.append(
                f"github/codeql-action/{action}: action is not pinned by a "
                f"40-hex commit SHA (found {step.get('uses')!r})"
            )
        step_with = step.get("with") if isinstance(step.get("with"), dict) else {}
        for key, value in expected.items():
            if step_with.get(key) != value:
                violations.append(
                    f"github/codeql-action/{action}: `with.{key}` drifted: "
                    f"{step_with.get(key)!r} != {value!r}"
                )
    return violations


def _job_violations(doc: dict) -> list[str]:
    jobs = doc.get("jobs")
    job = jobs.get(JOB_NAME) if isinstance(jobs, dict) else None
    if not isinstance(job, dict):
        return [f"jobs.{JOB_NAME}: analyze job is missing"]
    violations: list[str] = []
    permissions = job.get("permissions")
    if (
        not isinstance(permissions, dict)
        or permissions.get("security-events") != "write"
    ):
        violations.append(
            "jobs.analyze.permissions: security-events: write is required to "
            "upload SARIF"
        )
    entries = _matrix_entries(job)
    languages = [str(entry.get("language")) for entry in entries]
    if sorted(languages) != sorted(EXPECTED_LANGUAGES):
        violations.append(
            "jobs.analyze.strategy.matrix: languages drifted: "
            f"{languages!r} != {list(EXPECTED_LANGUAGES)!r}"
        )
    for entry in entries:
        language = str(entry.get("language"))
        if language in COMPILED_LANGUAGES and entry.get("build-mode") != "none":
            violations.append(
                f"jobs.analyze.strategy.matrix[{language}]: build-mode must be none — "
                "autobuild turns the weekly analysis into a full compiled build"
            )
    violations.extend(_step_violations(job))
    return violations


def workflow_violations(path: Path) -> list[str]:
    """Return every drift from the weekly-only CodeQL contract in *path*."""
    if not path.is_file():
        return [f"{path.name}: workflow file is missing"]
    try:
        doc = yaml.safe_load(path.read_text(encoding="utf-8"))
    except yaml.YAMLError as exc:
        return [f"{path.name}: unparseable YAML: {exc}"]
    if not isinstance(doc, dict):
        return [f"{path.name}: top-level YAML is not a mapping"]
    return [
        *_trigger_violations(doc),
        *_concurrency_violations(doc),
        *_job_violations(doc),
    ]


def _mutated_copy(tmp_path: Path, old: str, new: str) -> Path:
    text = CODEQL_FILE.read_text(encoding="utf-8")
    assert text.count(old) == 1, f"mutation anchor drifted: {old!r}"
    mutated = tmp_path / "codeql.yml"
    mutated.write_text(text.replace(old, new, 1), encoding="utf-8")
    return mutated


def test_codeql_workflow_keeps_the_weekly_only_contract():
    """The merged workflow runs only on schedule/dispatch for the five languages."""
    assert workflow_violations(CODEQL_FILE) == []


MUTATIONS = [
    pytest.param(
        "    workflow_dispatch:\n\npermissions:",
        "    workflow_dispatch:\n    push:\n        branches: [master]\n\npermissions:",
        "push/pull_request trigger(s) are back: push",
        id="push-trigger",
    ),
    pytest.param(
        "    workflow_dispatch:\n\npermissions:",
        "    workflow_dispatch:\n    pull_request:\n\npermissions:",
        "push/pull_request trigger(s) are back: pull_request",
        id="pull-request-trigger",
    ),
    pytest.param(
        "    workflow_dispatch:\n\npermissions:",
        "\npermissions:",
        "missing trigger(s): workflow_dispatch",
        id="drop-dispatch",
    ),
    pytest.param(
        '- cron: "42 5 * * 5"',
        '- cron: "0 3 * * *"',
        "triggers.schedule: crons drifted",
        id="cron-drift",
    ),
    pytest.param(
        "                    - language: actions\n",
        "",
        "jobs.analyze.strategy.matrix: languages drifted",
        id="drop-language",
    ),
    pytest.param(
        "                    - language: actions\n",
        "                    - language: actions\n"
        "                    - language: java-kotlin\n",
        "jobs.analyze.strategy.matrix: languages drifted",
        id="add-language",
    ),
    pytest.param(
        "                    - language: rust\n"
        "                      build-mode: none\n",
        "                    - language: rust\n",
        "matrix[rust]: build-mode must be none",
        id="rust-autobuild",
    ),
    pytest.param(
        "                    - language: c-cpp\n"
        "                      build-mode: none\n",
        "                    - language: c-cpp\n"
        "                      build-mode: autobuild\n",
        "matrix[c-cpp]: build-mode must be none",
        id="c-cpp-autobuild",
    ),
    pytest.param(
        "github/codeql-action/init@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "github/codeql-action/init@v4",
        "github/codeql-action/init: action is not pinned",
        id="unpin-init",
    ),
    pytest.param(
        "github/codeql-action/analyze@536ab0cf61cdc964bbc218ac93b5274e7c297b2c",
        "github/codeql-action/analyze@v4",
        "github/codeql-action/analyze: action is not pinned",
        id="unpin-analyze",
    ),
    pytest.param(
        '                  category: "/language:${{ matrix.language }}"\n',
        "",
        "github/codeql-action/analyze: `with.category` drifted",
        id="drop-category",
    ),
    pytest.param(
        '                  category: "/language:${{ matrix.language }}"',
        '                  category: "/language:rust"',
        "github/codeql-action/analyze: `with.category` drifted",
        id="category-drift",
    ),
    pytest.param(
        "            security-events: write\n",
        "",
        "jobs.analyze.permissions: security-events: write is required",
        id="drop-security-events",
    ),
    pytest.param(
        "    cancel-in-progress: false",
        "    cancel-in-progress: true",
        "concurrency: cancel-in-progress must stay off",
        id="cancel-in-progress",
    ),
    pytest.param(
        "    group: codeql\n",
        "    group-name: codeql\n",
        "concurrency: group is missing",
        id="drop-concurrency-group",
    ),
]


@pytest.mark.parametrize(("old", "new", "expected"), MUTATIONS)
def test_contract_drift_is_flagged(tmp_path, old, new, expected):
    """Each guarded clause, mutated in a copy, is caught by the same checker."""
    mutated = _mutated_copy(tmp_path, old, new)
    violations = workflow_violations(mutated)

    assert any(expected in violation for violation in violations), violations


def test_missing_workflow_is_flagged(tmp_path):
    """A dropped file cannot silently retire the weekly contract."""
    violations = workflow_violations(tmp_path / "codeql.yml")

    assert violations == ["codeql.yml: workflow file is missing"]
