"""Regression pins for the cargo-audit CI gate (task #2430, NFT-1).

The gate behavior, as declared in the task: a PR pipeline turns red on a
ranked advisory outside the ``.cargo/audit.toml`` allowlist, the warning
class (unmaintained / unsound / yanked) stays informational, and the
current tree passes. Three workflow facts carry that behavior, and none
of them is pinned by the generic guards: ``check_lightweight_delta``
verifies that classified flags are wired, but says nothing about the
audit command itself, the tool pin, or which components trigger it.

- the ``cargo-audit`` job must run a bare ``cargo audit`` (no ``-D`` /
  ``--deny`` — those would redden the job on the warning class) with a
  version-pinned tool installed through a SHA-pinned action;
- ``run_cargo_audit`` must trigger on the audit inputs (``core`` covers
  ``Cargo.lock`` and ``.cargo/audit.toml``) and on the workflow itself
  (``ci``) — as a disjunction, evaluated through the stand's own
  expression evaluator — and keep the HEAVY guards (owner word
  14.12.2026: docs-only and tests-only deltas skip it, push events
  carry the push guard);
- the job must be fail-closed: no ``continue-on-error`` at job or step
  level, or a red audit would surface as success at the gate;
- the job must sit inside the CI Gate: listed in ``check.needs`` with a
  gate assertion reading ``run_cargo_audit``.

The workflow rides the ``ci`` path component, so editing ci.yml flips
``run_python_tests`` and this file runs on the same PR that touched the
workflow. Pure file reads, no network.
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest
import yaml

from check_lightweight_delta import Case, classes_for, components_for, evaluate

_REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = _REPO_ROOT / ".github" / "workflows" / "ci.yml"
LIGHTWEIGHT_FILE = _REPO_ROOT / ".github" / "scripts" / "check_lightweight_delta.py"

JOB = "cargo-audit"
FLAG = "run_cargo_audit"
# A full-length commit SHA pin (`taiki-e/install-action@<40 hex>`), the
# repo convention for external actions: a tag pin moves under us.
SHA_PIN_RE = re.compile(r"^[0-9a-f]{40}$")
TOOL_PIN_RE = re.compile(r"^cargo-audit@\d+\.\d+\.\d+$")


def _workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def _job() -> dict:
    jobs = _workflow()["jobs"]
    assert JOB in jobs, f"job {JOB!r} disappeared from ci.yml (task #2430 gate)"
    return jobs[JOB]


def _step(name: str) -> dict:
    matches = [s for s in _job().get("steps") or [] if s.get("name") == name]
    assert len(matches) == 1, (
        f"expected exactly one step named {name!r} in job {JOB!r}, found {len(matches)}"
    )
    return matches[0]


def test_audit_job_runs_bare_cargo_audit():
    """The audit step is exactly `cargo audit` — no -D/--deny flags.

    A deny flag would fail the job on the warning class (unmaintained /
    unsound / yanked), which NFT-1 declares informational: the current
    tree carries 9 allowed yanked warnings and must stay green.
    """
    run = (_step("Audit dependencies").get("run") or "").strip()
    assert run == "cargo audit", (
        f"the audit step must run bare `cargo audit`, got {run!r}: "
        "deny flags would redden the warning class (task #2430, NFT-1)"
    )


def test_audit_tool_is_version_and_sha_pinned():
    """The installer action is SHA-pinned and the tool version-pinned."""
    step = _step("Install cargo-audit")
    uses = str(step.get("uses") or "")
    action, _, pin = uses.partition("@")
    assert action == "taiki-e/install-action", f"unexpected installer: {uses!r}"
    assert SHA_PIN_RE.match(pin), (
        f"install-action must be pinned by full commit SHA, got {uses!r}"
    )
    tool = (step.get("with") or {}).get("tool") or ""
    assert TOOL_PIN_RE.match(str(tool)), (
        f"cargo-audit must carry an exact version pin, got {tool!r}"
    )


def _flag_value(components, classes, *, is_pr=True):
    expr = _workflow()["jobs"]["changes"]["outputs"][FLAG]
    case = Case("cargo-audit probe", (), classes, is_pr=is_pr)
    return evaluate(expr, set(components), classes, case)


@pytest.mark.parametrize(
    ("components", "classes", "is_pr", "expected"),
    [
        ({"core"}, {"tests_only": False, "docs_only": False}, True, True),
        ({"ci"}, {"tests_only": False, "docs_only": False}, True, True),
        (set(), {"tests_only": False, "docs_only": False}, True, False),
        ({"core"}, {"tests_only": True, "docs_only": False}, True, False),
        ({"core"}, {"tests_only": False, "docs_only": True}, True, False),
        (set(), {"tests_only": False, "docs_only": False}, False, True),
    ],
)
def test_run_cargo_audit_trigger_semantics(components, classes, is_pr, expected):
    """The flag is a disjunction core||ci under the HEAVY guards.

    Evaluated, not text-matched: a component-set assertion cannot tell
    `||` from `&&`, and `&&` would silently ungate a config-only PR
    (core without ci — scenario 3 of the task). Push events force the
    full run regardless of components.
    """
    assert _flag_value(components, classes, is_pr=is_pr) is expected


def test_config_only_pr_triggers_run_cargo_audit():
    """A PR touching only .cargo/audit.toml runs the audit job.

    Scenario 3 of the task, through the real path filters: the config
    file must land in `core` and flip the flag on.
    """
    wf = _workflow()
    detectors = [
        s for s in wf["jobs"]["changes"]["steps"] if s.get("id") == "components"
    ]
    assert len(detectors) == 1, "expected one component detector in changes"
    filters = yaml.safe_load(detectors[0]["with"]["filters"])
    files = (".cargo/audit.toml",)
    components = components_for(files, filters)
    classes = classes_for(files, filters)
    assert "core" in components, (
        f"audit config must map to core, got {sorted(components)}"
    )
    case = Case("config only", files, classes)
    expr = wf["jobs"]["changes"]["outputs"][FLAG]
    assert evaluate(expr, components, classes, case) is True


def _continue_on_error_disabled(node: dict) -> bool:
    """True when continue-on-error is absent or explicitly false.

    Normalized across spellings: YAML parses bare `true` to bool, but
    `"true"` and `${{ true }}` arrive as strings — GitHub treats those
    as enabled too, so only None / False / "false" count as disabled.
    """
    value = node.get("continue-on-error")
    return (
        value is None
        or value is False
        or (isinstance(value, str) and value.strip().lower() == "false")
    )


def test_audit_job_is_fail_closed():
    """No continue-on-error at job or step level, in any spelling.

    With it, a red `cargo audit` surfaces as `success` in
    needs.cargo-audit.result: the gate passes and NFT-1 is dead while
    every other pin stays green.
    """
    assert _continue_on_error_disabled(_job()), (
        "the cargo-audit job must not enable continue-on-error (any spelling)"
    )
    assert _continue_on_error_disabled(_step("Audit dependencies")), (
        "the audit step must not enable continue-on-error (any spelling)"
    )


def test_run_cargo_audit_is_classified_heavy():
    """HEAVY_FLAGS membership pins the flag in check_wiring's contract.

    check_lightweight_delta only enforces the push guard and the gate
    line for classified flags; dropping the classification would
    silently unpin both for this job.
    """
    text = LIGHTWEIGHT_FILE.read_text(encoding="utf-8")
    # The tuple may live in a split sibling module in the same directory.
    for sibling in sorted(LIGHTWEIGHT_FILE.parent.glob("_check_lightweight_delta*.py")):
        text += "\n" + sibling.read_text(encoding="utf-8")
    block = re.search(r"^HEAVY_FLAGS = \((.*?)^\)", text, re.M | re.S)
    assert block, "HEAVY_FLAGS tuple not found in check_lightweight_delta.py"
    assert f'"{FLAG}"' in block.group(1), (
        f"{FLAG} must stay in HEAVY_FLAGS (task #2430 owner decision)"
    )


def test_cargo_audit_job_is_inside_the_ci_gate():
    """The job is in check.needs and its gate line reads the flag.

    A job outside check.needs runs ungated: its red result would never
    block a merge (the hole the gate-completeness guard exists for);
    a gate line without the flag lets a skipped-but-required audit
    pass silently.
    """
    check = _workflow()["jobs"]["check"]
    needs = check.get("needs") or []
    assert JOB in needs, f"{JOB} missing from check.needs — the gate cannot see it"
    gate = "\n".join(str(s.get("run") or "") for s in check.get("steps") or [])
    assert re.search(rf'gate "{JOB}".*?outputs\.{FLAG}', gate), (
        f'the gate must assert "{JOB}" against {FLAG}'
    )
    job_if = " ".join(str(_job().get("if") or "").split())
    assert job_if == f"needs.changes.outputs.{FLAG} == 'true'", (
        f"{JOB} must run exactly when {FLAG} is true, got if: {job_if!r}"
    )
