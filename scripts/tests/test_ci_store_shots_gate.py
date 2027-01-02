"""Regression pins for the store-screenshots-only CI path.

A PR that changes only store screenshots (``end2end/documentation/**`` or
``docs/store-screenshots/**``) requests ``python-tests``; that job waits for
``cdn-download``. If ``store_shots`` is missing from ``run_cdn_download``,
GitHub skips the dependency and cascades the skip into ``python-tests`` even
though its own flag is true — the gate then goes red (ci.yml invariant 2).
The workflow is the only executable statement of this graph, so the pins read
it and exercise the guard with the stand's evaluator. Pure file reads — no
network, no corpus.
"""

from __future__ import annotations

from pathlib import Path

import pytest
import yaml

import check_filtered_needs as guard
import ci_delta_inputs as step_inputs
from ci_delta_model import (
    CLASS_FILTERS,
    Case,
    classes_for,
    components_for,
    evaluate,
    matches_any,
)

_REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = _REPO_ROOT / ".github" / "workflows" / "ci.yml"
STORE_ONLY_CASES = (
    (
        "end2end/documentation/features/home/screenshots/home--home--desktop--ru-RU.png",
        "end2end/documentation/inventory.toml",
    ),
    ("docs/store-screenshots/feature-graphic.png", "docs/store-screenshots/play.png"),
)
STORE_CLAUSE = "steps.components.outputs.store_shots == 'true'"


def _workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def _component_filters(wf: dict) -> dict:
    detectors = [
        s for s in wf["jobs"]["changes"]["steps"] if s.get("id") == "components"
    ]
    assert len(detectors) == 1, "expected one component detector in changes"
    return yaml.safe_load(detectors[0]["with"]["filters"])


@pytest.mark.parametrize("files", STORE_ONLY_CASES)
def test_store_only_delta_seeds_the_artifact_and_keeps_the_suite(files):
    wf = _workflow()
    all_filters = _component_filters(wf)
    components = components_for(files, all_filters)
    classes = classes_for(files, all_filters)
    outputs = wf["jobs"]["changes"]["outputs"]
    case = Case("store only", files, classes)
    flags = {
        name: evaluate(outputs[name], components, classes, case)
        for name in ("run_cdn_download", "run_python_tests", "run_lint")
    }
    # The Screen Examiner left CI on 2026-12-17 (owner order,
    # uwuwu#2647): a documentation delta matches only `store_shots`.
    expected_components = {"store_shots"}
    assert components == expected_components
    assert flags == {
        "run_cdn_download": True,
        "run_python_tests": True,
        "run_lint": False,
    }, "a store-only PR must seed the corpus and run python-tests, not the full lint"


def test_guard_accepts_the_real_workflow():
    wf = _workflow()
    guard.check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_guard_rejects_the_missing_store_shots_cdn_link():
    """Red-green: replacing the fix with False must fail with the store witness."""
    wf = _workflow()
    outputs = wf["jobs"]["changes"]["outputs"]
    changes = outputs["run_cdn_download"]
    assert changes.count(STORE_CLAUSE) == 1, (
        "the pin itself drifted from the expression"
    )
    outputs["run_cdn_download"] = changes.replace(STORE_CLAUSE, "False")
    with pytest.raises(AssertionError, match="store_shots"):
        guard.check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_flag_from_if_accepts_only_one_wrapped_flag():
    assert (
        guard.flag_from_if(
            "python-tests", "${{ needs.changes.outputs.run_python_tests == 'true' }}"
        )
        == "run_python_tests"
    )
    with pytest.raises(AssertionError, match=r"expected one run_\* flag"):
        guard.flag_from_if(
            "mixed",
            "needs.changes.outputs.run_a == 'true' || needs.changes.outputs.run_b == 'true'",
        )


def test_flag_from_if_rejects_flag_with_an_extra_clause():
    """Fail-closed: a composite `if` must not parse as a single flag."""
    with pytest.raises(AssertionError, match="unknown if form"):
        guard.flag_from_if(
            "composite",
            "needs.changes.outputs.run_x == 'true' && github.actor != 'dependabot[bot]'",
        )


def test_first_violation_scans_all_subsets_and_class_states():
    """Narrowing either loop would hide the witness in the third state."""
    outputs = {"run_a": "A", "run_b": "B"}
    subsets = [set(), {"core"}, {"python"}]
    target = {"tests_only": False, "docs_only": True}

    def evaluate_only(expr, subset, classes, case):
        return expr == "A" and subset == {"core"} and classes == target

    assert guard.first_violation(outputs, "run_a", "run_b", subsets, evaluate_only) == (
        ["core"],
        target,
    )


def test_guard_rejects_stale_exception_job(monkeypatch):
    monkeypatch.setattr(
        guard,
        "IF_EXCEPTIONS",
        {
            "check": "always()",
            "e2e-report": "!cancelled() && needs.e2e.result != 'skipped'",
            "ghost-job": "always()",
        },
    )
    wf = _workflow()
    with pytest.raises(AssertionError, match="stale exception job"):
        guard.check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_guard_rejects_single_flag_pinned_exception(monkeypatch):
    monkeypatch.setattr(
        guard,
        "IF_EXCEPTIONS",
        {
            "check": "needs.changes.outputs.run_lint == 'true'",
            "e2e-report": "!cancelled() && needs.e2e.result != 'skipped'",
        },
    )
    wf = _workflow()
    # Match the pin so the only defect is the single-flag exception itself.
    wf["jobs"]["check"]["if"] = "needs.changes.outputs.run_lint == 'true'"
    with pytest.raises(AssertionError, match=r"must not be a run_\* flag"):
        guard.check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_guard_rejects_drifted_pinned_if(monkeypatch):
    """The third exception cross-check: a pinned expression must not drift."""
    monkeypatch.setattr(
        guard,
        "IF_EXCEPTIONS",
        {
            "check": "always() && false",
            "e2e-report": "!cancelled() && needs.e2e.result != 'skipped'",
        },
    )
    wf = _workflow()
    with pytest.raises(AssertionError, match="pinned if drifted"):
        guard.check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_step_inputs_reject_a_module_no_component_enables():
    """Red-green: a gate module outside every component must name itself."""
    wf = _workflow()
    all_filters = _component_filters(wf)
    all_filters["python"] = [p for p in all_filters["python"] if p != "scripts/**"]
    all_filters["store_shots"] = [
        p for p in all_filters["store_shots"] if not p.startswith("scripts/_store")
    ]
    with pytest.raises(AssertionError, match="_store_screenshots_proof.py"):
        step_inputs.check_step_inputs(wf, all_filters)


def test_step_inputs_reject_a_composite_if_outside_the_pin():
    """A composite `if` must fail loudly, never leave the pin silently."""
    wf = _workflow()
    job = next(
        name
        for name, spec in wf["jobs"].items()
        if name not in guard.IF_EXCEPTIONS
        and str(spec.get("if") or "").strip()
        and spec.get("steps")
    )
    wf["jobs"][job]["if"] = "always() && false"
    with pytest.raises(AssertionError, match="expected one run_\\* flag"):
        step_inputs.check_step_inputs(wf, _component_filters(wf))


def test_step_script_sees_a_path_behind_a_variable():
    run = 'python3 "$GITHUB_WORKSPACE/.github/scripts/android_build_retry.py" -- x'
    assert step_inputs.STEP_SCRIPT.findall(run) == [
        ".github/scripts/android_build_retry.py"
    ]


def test_store_shots_component_covers_the_gate_imports():
    """The store_shots component lists each module the gate imports."""
    wf = _workflow()
    all_filters = _component_filters(wf)
    closure = step_inputs.python_closure(
        "scripts/store_screenshots.py", set(step_inputs.tracked_files())
    )
    uncovered = [p for p in closure if not matches_any(p, all_filters["store_shots"])]
    assert uncovered == [], f"store_shots misses gate inputs: {uncovered}"
