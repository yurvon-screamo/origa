"""Regression pins for the store-screenshots-only CI path.

A PR that changes only ``docs/ui-screenshots/**`` requests ``python-tests``;
that job waits for ``cdn-download``. If ``store_shots`` is missing from
``run_cdn_download``, GitHub skips the dependency and cascades the skip into
``python-tests`` even though its own flag is true — the gate then goes red
(ci.yml invariant 2). The workflow is the only executable statement of this
graph, so the pins read it and exercise the guard with the stand's evaluator.
Pure file reads — no network, no corpus.
"""

from __future__ import annotations

import sys
from pathlib import Path

import pytest
import yaml

_REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_REPO_ROOT / ".github" / "scripts"))

from check_filtered_needs import check_filtered_needs, flag_from_if  # noqa: E402
from check_lightweight_delta import (  # noqa: E402
    Case,
    classes_for,
    components_for,
    evaluate,
)

CI_FILE = _REPO_ROOT / ".github" / "workflows" / "ci.yml"
CLASS_FILTERS = ("changed", "tests", "docs_md")
STORE_ONLY_FILES = (
    "docs/ui-screenshots/images/home--home--desktop--ru-RU.png",
    "docs/ui-screenshots/README.md",
)
CDN_LINK = "steps.components.outputs.store_shots == 'true' ||"


def _workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def _component_filters(wf: dict) -> dict:
    detectors = [
        s for s in wf["jobs"]["changes"]["steps"] if s.get("id") == "components"
    ]
    assert len(detectors) == 1, "expected one component detector in changes"
    return yaml.safe_load(detectors[0]["with"]["filters"])


def test_store_only_delta_seeds_the_artifact_and_keeps_the_suite():
    wf = _workflow()
    all_filters = _component_filters(wf)
    components = components_for(STORE_ONLY_FILES, all_filters)
    classes = classes_for(STORE_ONLY_FILES, all_filters)
    outputs = wf["jobs"]["changes"]["outputs"]
    case = Case("store only", STORE_ONLY_FILES, classes)
    flags = {
        name: evaluate(outputs[name], components, classes, case)
        for name in ("run_cdn_download", "run_python_tests", "run_lint")
    }
    assert components == {"store_shots"}
    assert flags == {
        "run_cdn_download": True,
        "run_python_tests": True,
        "run_lint": False,
    }, "a store-only PR must seed the corpus and run python-tests, not the full lint"


def test_guard_accepts_the_real_workflow():
    wf = _workflow()
    check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_guard_rejects_the_missing_store_shots_cdn_link():
    """Red-green: dropping the one-line fix must fail with the store witness."""
    wf = _workflow()
    outputs = wf["jobs"]["changes"]["outputs"]
    changes = outputs["run_cdn_download"]
    assert CDN_LINK in changes, "the pin itself drifted from the workflow expression"
    outputs["run_cdn_download"] = changes.replace(CDN_LINK, "")
    with pytest.raises(AssertionError, match="store_shots"):
        check_filtered_needs(wf, _component_filters(wf), CLASS_FILTERS, evaluate)


def test_flag_from_if_accepts_only_one_wrapped_flag():
    assert (
        flag_from_if(
            "python-tests", "${{ needs.changes.outputs.run_python_tests == 'true' }}"
        )
        == "run_python_tests"
    )
    with pytest.raises(AssertionError, match=r"expected one run_\* flag"):
        flag_from_if(
            "mixed",
            "needs.changes.outputs.run_a == 'true' || needs.changes.outputs.run_b == 'true'",
        )
