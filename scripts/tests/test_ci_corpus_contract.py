"""Regression pins for the two corpus modes in CI (ADR-083/080).

CI seeds ``cdn/`` before the corpus-present suites: a missing corpus or
a drifted pin is a hard failure in ``origa::corpus::corpus_available`` /
``corpus_pin_matches``, never a green skip. Consumers restore the
``cdn-data-v15-<manifest files sha256>`` cache entry (uwuwu#3200) and unpack the
``cdn-data`` artifact only on a cache miss. The corpus-less lib step keeps
the other half of the contract honest: with the canonical empty overrides
(``CI: ""``, ``ORIGA_CDN_DIR: ""``) every corpus fixture probes, prints its
marker and bails out — a regression back to unwrap()/expect() turns it red.

The workflow text is the only executable statement the repo makes about the
wiring (same doctrine as ``test_ci_no_fail_fast.py``). These pins assert:

1. ``python-tests`` waits for ``cdn-download`` and seeds ``cdn/`` (cache
   restore, artifact on miss) before pytest — the corpus anchor test resolves
   ``$ORIGA_CDN_DIR``.
   Every ``cdn-data`` artifact download in ``ci.yml`` is conditional on a
   cache miss: the unconditional downloads cost 563 MB × 14 per run.
2. ``run_cdn_download`` includes the python component, so the dependency is a
   subset relation and cannot cause an illegal skipped-dependency cascade.
3. the ``test`` job runs the corpus-less lib step with both empty overrides
   before ``cdn/`` is seeded.
4. another workflow (``weekly-quality.yml``) resolves the corpus it unpacks.

Pure file reads, no network.
"""

from __future__ import annotations

from pathlib import Path

import pytest
import yaml

_REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = _REPO_ROOT / ".github" / "workflows" / "ci.yml"

PYTHON_JOB = "python-tests"
RESTORE_STEP = "Restore CDN data"
ARTIFACT_UNPACK_STEP = "Download CDN artifact (cache miss)"
DOWNLOAD_STEP = "Download CDN data"
ARTIFACT_UPLOAD_STEP = "Upload CDN artifact"
PYTEST_STEP = "Run pytest"
TEST_JOB = "test"
CORPUS_LESS_STEP = "Run tests (corpus-less)"
RESTORE_ONLY_JOBS = (
    PYTHON_JOB,
    TEST_JOB,
    "wasm-test",
    "e2e-build",
    "e2e-build-analytics",
    "android-smoke",
    "e2e",
)


def _workflow(path: Path = CI_FILE) -> dict:
    return yaml.safe_load(path.read_text(encoding="utf-8"))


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
    needs = _workflow()["jobs"][PYTHON_JOB].get("needs") or []
    assert "cdn-download" in needs, (
        "python-tests lost its cdn-download dependency: the corpus anchor test "
        "would fail on every python PR for lack of corpus"
    )
    restore = _step_index(PYTHON_JOB, RESTORE_STEP)
    unpack = _step_index(PYTHON_JOB, ARTIFACT_UNPACK_STEP)
    pytest = _step_index(PYTHON_JOB, PYTEST_STEP)
    assert restore < unpack < pytest, (
        "cdn/ must be seeded (restore, then the artifact on a miss) before "
        "pytest: $ORIGA_CDN_DIR points at <workspace>/cdn, so a later seed "
        "leaves the anchor test failing or skipping"
    )


def test_consumers_restore_the_cache_and_fall_back_to_the_artifact():
    """Restore-only consumers never write the cache nor hit the prod CDN."""
    for job_name in RESTORE_ONLY_JOBS:
        steps = _steps_of(job_name)
        restore = steps[_step_index(job_name, RESTORE_STEP)]
        assert "download-cdn" in str(restore.get("uses")), (
            f"{job_name}: {RESTORE_STEP!r} must use the download-cdn action"
        )
        assert restore.get("with", {}).get("restore-only") is True, (
            f"{job_name}: {RESTORE_STEP!r} must pass restore-only: true — a "
            "consumer that saves the cache races cdn-download for the key"
        )
        assert restore.get("id") == "cdn", (
            f"{job_name}: {RESTORE_STEP!r} must keep id 'cdn': the fallback "
            "step reads steps.cdn.outputs.cache_miss"
        )
        unpack = steps[_step_index(job_name, ARTIFACT_UNPACK_STEP)]
        assert "cache_miss" in str(unpack.get("if")), (
            f"{job_name}: the cdn-data artifact must be downloaded only on a "
            "cache miss (uwuwu#3200)"
        )


@pytest.mark.parametrize(
    "workflow", sorted((_REPO_ROOT / ".github" / "workflows").glob("*.yml"))
)
def test_cdn_data_artifact_downloads_are_conditional(workflow: Path):
    """An unconditional cdn-data download is the 563 MB × 14 regression."""
    jobs = _workflow(workflow).get("jobs") or {}
    offenders = []
    for job_name, job in jobs.items():
        for step in job.get("steps") or []:
            uses = str(step.get("uses") or "")
            if "download-artifact" not in uses:
                continue
            if step.get("with", {}).get("name") != "cdn-data":
                continue
            if "cache_miss" in str(step.get("if")):
                continue
            offenders.append(f"{job_name}: {step.get('name')!r}")
    assert not offenders, (
        f"{workflow.name}: unconditional cdn-data download: {offenders}"
    )


def test_cdn_download_uploads_the_artifact_only_on_a_cache_miss():
    """On a cache hit every consumer restores the entry: no one reads the artifact."""
    steps = _steps_of("cdn-download")
    download = steps[_step_index("cdn-download", DOWNLOAD_STEP)]
    assert download.get("id") == "cdn", (
        f"{DOWNLOAD_STEP!r} in cdn-download must keep id 'cdn': the upload step "
        "reads steps.cdn.outputs.cache_miss"
    )
    upload = steps[_step_index("cdn-download", ARTIFACT_UPLOAD_STEP)]
    assert _step_index("cdn-download", DOWNLOAD_STEP) < _step_index(
        "cdn-download", ARTIFACT_UPLOAD_STEP
    ), f"{ARTIFACT_UPLOAD_STEP!r} must follow {DOWNLOAD_STEP!r}"
    condition = str(upload.get("if") or "")
    assert "steps.cdn.outputs.cache_miss == 'true'" in condition, (
        f"{ARTIFACT_UPLOAD_STEP!r} must run only when steps.cdn.outputs.cache_miss "
        "is 'true': the 563 MB upload costs 26–31 s on the critical path of "
        "every consumer (uwuwu#3223)"
    )


@pytest.mark.parametrize(
    "workflow", sorted((_REPO_ROOT / ".github" / "workflows").glob("*.yml"))
)
def test_cdn_data_artifact_uploads_are_conditional(workflow: Path):
    """An unconditional cdn-data upload is the 26–31 s × every run regression."""
    jobs = _workflow(workflow).get("jobs") or {}
    offenders = []
    for job_name, job in jobs.items():
        for step in job.get("steps") or []:
            if "upload-artifact" not in str(step.get("uses") or ""):
                continue
            if step.get("with", {}).get("name") != "cdn-data":
                continue
            if "cache_miss" in str(step.get("if")):
                continue
            offenders.append(f"{job_name}: {step.get('name')!r}")
    assert not offenders, f"{workflow.name}: unconditional cdn-data upload: {offenders}"


def test_python_delta_triggers_corpus_download():
    """The dependency is legal only when a python delta also seeds the corpus."""
    changes = _workflow()["jobs"]["changes"]["outputs"]["run_cdn_download"]
    assert "steps.components.outputs.python == 'true'" in changes, (
        "run_cdn_download no longer includes the python component: a "
        "python-only PR would skip cdn-download while python-tests waits on it "
        "(CI gate invariant #2 — illegal skipped-dependency cascade)"
    )
    assert "#" not in changes, (
        "a comment inside the folded scalar became part of the GitHub "
        "expression and invalidates the workflow"
    )


def test_corpus_less_step_uses_the_canonical_empty_overrides():
    """The local-skip branch must be exercised before cdn/ is seeded."""
    corpus_less = _step_index(TEST_JOB, CORPUS_LESS_STEP)
    unpack = _step_index(TEST_JOB, ARTIFACT_UNPACK_STEP)
    assert corpus_less < unpack, (
        "the corpus-less step must run before cdn/ is seeded: it is "
        "absent by construction only while cdn/ is not seeded"
    )
    env = _steps_of(TEST_JOB)[corpus_less].get("env") or {}
    assert env.get("ORIGA_CDN_DIR") == "", (
        "the empty $ORIGA_CDN_DIR is the canonical unset (ADR-024): without "
        "it the step's corpus state depends on runner state"
    )
    assert env.get("CI") == "", (
        'CI: "" is the canonical unset for the mode gate (ADR-024): with CI '
        "still true the corpus-less step would fail loudly instead of "
        "checking the local skip contract"
    )
    assert "cargo test -p origa --lib" in (
        _steps_of(TEST_JOB)[corpus_less].get("run") or ""
    )


def test_coverage_job_resolves_the_unpacked_corpus():
    """Another workflow seeds cdn/ too — it needs the same resolver override."""
    coverage = _workflow(_REPO_ROOT / ".github" / "workflows" / "weekly-quality.yml")[
        "jobs"
    ]["coverage"]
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


# --- Parser units (synthetic inputs, fail-loud contract) -------------------


def test_missing_unpack_step_fails_loud():
    """The position pin cannot silently pass when the reference step dies."""
    with pytest.raises(AssertionError, match="exactly one step named"):
        _step_index(PYTHON_JOB, "Nonexistent Step")


def test_job_missing_fails_loud():
    with pytest.raises(AssertionError, match="disappeared from ci.yml"):
        _steps_of("nonexistent-job")


# --- One manifest snapshot per run + dev corpus (uwuwu #3578) ----------------


def test_cdn_download_publishes_the_snapshot_cache_key():
    """Consumers must take the key from cdn-download, never re-derive it."""
    outputs = _workflow()["jobs"]["cdn-download"].get("outputs") or {}
    assert outputs.get("cache_key") == "${{ steps.cdn.outputs.cache_key }}", (
        "cdn-download must publish steps.cdn.outputs.cache_key: without it "
        "every consumer re-hashes the live dev manifest and a mid-run dev "
        "deploy splits the run (uwuwu #3571)"
    )


def test_every_consumer_passes_the_snapshot_cache_key():
    for job_name in RESTORE_ONLY_JOBS:
        needs = _workflow()["jobs"][job_name].get("needs") or []
        assert "cdn-download" in needs, (
            f"{job_name}: must need cdn-download directly — its cache-key "
            "input reads needs.cdn-download.outputs (actionlint pins the "
            "reference; the e2e job historically reached the corpus "
            "transitively through e2e-build)"
        )
        steps = _steps_of(job_name)
        restore = steps[_step_index(job_name, RESTORE_STEP)]
        assert (
            restore.get("with", {}).get("cache-key")
            == "${{ needs.cdn-download.outputs.cache_key }}"
        ), (
            f"{job_name}: must pass cache-key from cdn-download outputs — "
            "an empty key re-derives the digest from the live manifest"
        )


@pytest.mark.parametrize(
    "workflow_name",
    ["ci.yml", "seed-cache.yml", "weekly-quality.yml"],
)
def test_non_release_workflows_read_the_dev_corpus(workflow_name: str):
    text = (_REPO_ROOT / ".github" / "workflows" / workflow_name).read_text(
        encoding="utf-8"
    )
    assert "vars.ORIGA_CDN_DEV_BASE_URL" in text, (
        f"{workflow_name}: the corpus must come from the dev bucket "
        "(uwuwu #3578 R-3)"
    )
    assert "vars.ORIGA_CDN_BASE_URL" not in text, (
        f"{workflow_name}: the production CDN var must not appear outside "
        "the release workflows (tauri.yml, docker.yml)"
    )


@pytest.mark.parametrize("workflow_name", ["tauri.yml", "docker.yml"])
def test_release_workflows_keep_the_production_cdn(workflow_name: str):
    text = (_REPO_ROOT / ".github" / "workflows" / workflow_name).read_text(
        encoding="utf-8"
    )
    assert "vars.ORIGA_CDN_BASE_URL" in text, (
        f"{workflow_name}: release builds keep baking the production CDN"
    )


def test_composite_exposes_and_honours_the_snapshot_key():
    action = (
        _REPO_ROOT / ".github" / "actions" / "download-cdn" / "action.yml"
    ).read_text(encoding="utf-8")
    assert "cache_key:" in action and "steps.resolve.outputs.key" in action, (
        "the composite must output the resolved cache key"
    )
    assert "SNAPSHOT_KEY" in action and "--hash-manifest cdn/manifest.json" in action, (
        "with a pinned cache-key the verify step must judge freshness "
        "against the snapshot manifest inside the corpus, not the live one"
    )
