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
from check_lightweight_delta import (
    CLASS_FILTERS,
    Case,
    classes_for,
    components_for,
    evaluate,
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
    # A documentation delta also matches the `examiner` component
    # (task #2097): the static exam reads the same tree.
    expected_components = (
        {"store_shots", "examiner"}
        if files[0].startswith("end2end/documentation/")
        else {"store_shots"}
    )
    assert components == expected_components
    assert flags == {
        "run_cdn_download": True,
        "run_python_tests": True,
        "run_lint": False,
    }, "a store-only PR must seed the corpus and run python-tests, not the full lint"


EXAMINER_INPUT_FILES = (
    # The orchestration module extracted in review round 2 (task #2097);
    # its path must reach the PR examiner job like every other input.
    "end2end/scripts/shots-exam-static.ts",
    "end2end/scripts/shots.ts",
    # Direct runtime imports of the static contour outside examiner/**:
    # readFrames (shots-exam-static.ts) and sha256Hex (static.ts) —
    # review round 3, task #2097.
    "end2end/shots/frames.ts",
    "end2end/shots/inventory.generated.ts",
    "end2end/shots/inventory-toml.ts",
    "end2end/scripts/gen-inventory.ts",
    "end2end/shots/manifest.ts",
    "end2end/shots/examiner/static.ts",
    "end2end/shots/examiner/tiers.ts",
    "end2end/shots/examiner/canary-fixtures/manifest.json",
    "end2end/package.json",
    "end2end/package-lock.json",
)


@pytest.mark.parametrize("file", EXAMINER_INPUT_FILES)
def test_examiner_inputs_trigger_run_examiner(file):
    """A PR touching only an examiner input must run the examiner job.

    The trigger must cover the actual inputs (ci.yml invariant 3, the
    #791 class): a legal path-skip with a green Gate would merge a
    broken exam-static contour unproven. Pin (tester, #2097): removing
    `end2end/scripts/shots-exam-static.ts` from the examiner filter
    (the state at head 3a7d247b0) makes this case red.
    """
    wf = _workflow()
    all_filters = _component_filters(wf)
    components = components_for([file], all_filters)
    classes = classes_for([file], all_filters)
    case = Case("examiner input", [file], classes)
    assert (
        evaluate(
            wf["jobs"]["changes"]["outputs"]["run_examiner"],
            components,
            classes,
            case,
        )
        is True
    ), f"{file} must trigger run_examiner (components={sorted(components)})"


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
