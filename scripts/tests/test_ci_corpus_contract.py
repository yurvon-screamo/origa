"""Regression pins for the corpus fail-loud contract in CI (ADR-083/080).

CI unpacks ``cdn-data`` before every test suite: a missing corpus or a drifted
pin is a hard failure in ``origa::corpus::corpus_available`` /
``corpus_pin_matches``, never a green skip. The former corpus-less step only
exercised the local skip branch; that branch is now covered by mode-injected
unit tests and the two-mode guard in ``grammar_pin_gate_e2e.rs``, so an
intentionally unverified CI step would contradict the contract.

The workflow text is the only executable statement the repo makes about the
wiring (same doctrine as ``test_ci_no_fail_fast.py``). These pins assert:

1. ``python-tests`` waits for ``cdn-download`` and unpacks the artifact before
   pytest — the corpus anchor test resolves ``$ORIGA_CDN_DIR``.
2. ``run_cdn_download`` includes the python component, so the dependency is a
   subset relation and cannot cause an illegal skipped-dependency cascade.
3. the ``test`` job has no corpus-less step and no empty ``ORIGA_CDN_DIR``
   override — no CI suite may run the unverified branch.

Pure file reads, no network.
"""

from __future__ import annotations

from pathlib import Path

import pytest
import yaml

_REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = _REPO_ROOT / ".github" / "workflows" / "ci.yml"

PARENT_JOB = "python-tests"
ARTIFACT_UNPACK_STEP = "Download CDN artifact"
PYTEST_STEP = "Run pytest"
CORPUS_LESS_STEP = "Run tests (corpus-less)"
TEST_JOB = "test"


def _workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def _steps_of(job_name: str) -> list[dict]:
    jobs = _workflow()["jobs"]
    assert job_name in jobs, f"job {job_name!r} disappeared from ci.yml"
    steps = jobs[job_name].get("steps") or []
    assert steps, f"job {job_name!r} lost its steps"
    return steps


def _step_index(job_name: str, step_name: str) -> int:
    steps = _steps_of(job_name)
    matches = [i for i, s in enumerate(steps) if s.get("name") == step_name]
    assert len(matches) == 1, (
        f"expected exactly one step named {step_name!r} in job {job_name!r}, "
        f"found {len(matches)}"
    )
    return matches[0]


def test_python_tests_waits_for_the_corpus_artifact():
    """The anchor test must never run on a runner without the corpus."""
    needs = _workflow()["jobs"][PARENT_JOB].get("needs") or []
    assert "cdn-download" in needs, (
        "python-tests lost its cdn-download dependency: the corpus anchor test "
        "would fail on every python PR for lack of corpus"
    )
    unpack = _step_index(PARENT_JOB, ARTIFACT_UNPACK_STEP)
    pytest = _step_index(PARENT_JOB, PYTEST_STEP)
    assert unpack < pytest, (
        "the CDN artifact must be unpacked before pytest: $ORIGA_CDN_DIR "
        "points at <workspace>/cdn, so a later unpack leaves the anchor test "
        "failing or, worse, skipping"
    )


def test_python_delta_triggers_corpus_download():
    """The dependency is legal only when a python delta also seeds the corpus."""
    changes = _workflow()["jobs"]["changes"]["outputs"]["run_cdn_download"]
    assert "steps.components.outputs.python == 'true'" in changes, (
        "run_cdn_download no longer includes the python component: a "
        "python-only PR would skip cdn-download while python-tests waits on it "
        "(CI gate invariant #2 — illegal skipped-dependency cascade)"
    )


def test_coverage_job_resolves_the_unpacked_corpus():
    """Another workflow unpacks cdn/ too — it needs the same resolver override."""
    coverage = yaml.safe_load(
        (_REPO_ROOT / ".github" / "workflows" / "weekly-quality.yml").read_text(
            encoding="utf-8"
        )
    )["jobs"]["coverage"]
    env = coverage.get("env") or {}
    assert env.get("ORIGA_CDN_DIR") == "${{ github.workspace }}/cdn", (
        "the coverage job unpacks cdn-data but does not point $ORIGA_CDN_DIR at it: "
        "corpus tests would fail as an unseeded machine instead of checking content"
    )
    steps = coverage.get("steps") or []
    unpack = [i for i, s in enumerate(steps) if "download-cdn" in str(s.get("uses"))]
    collect = [i for i, s in enumerate(steps) if "cargo llvm-cov" in str(s.get("run"))]
    assert unpack and collect and unpack[0] < collect[0], (
        "the coverage job must unpack the corpus before collecting coverage"
    )


def test_test_job_has_no_corpus_less_step():
    """No CI suite may execute the unverified local-skip branch."""
    steps = _steps_of(TEST_JOB)
    assert not any(s.get("name") == CORPUS_LESS_STEP for s in steps), (
        f"step {CORPUS_LESS_STEP!r} returned: a green corpus-less CI run is "
        "not proof that any invariant was checked"
    )
    assert not any((s.get("env") or {}).get("ORIGA_CDN_DIR") == "" for s in steps), (
        "a test step overrides ORIGA_CDN_DIR to the empty unset: CI must "
        "resolve the corpus from the artifact, not simulate an unseeded machine"
    )


# --- Parser units (synthetic inputs, fail-loud contract) -------------------


def test_missing_unpack_step_fails_loud():
    """The position pin cannot silently pass when the reference step dies."""
    with pytest.raises(AssertionError, match="exactly one step named"):
        _step_index(PARENT_JOB, "Nonexistent Step")


def test_job_missing_fails_loud():
    with pytest.raises(AssertionError, match="disappeared from ci.yml"):
        _steps_of("nonexistent-job")
