"""Pins for the Docker Hub pull retry wrapper and its CI wiring (uwuwu#2718).

Run 49898403699 on master head a34d355b reds the required gate on Docker Hub
auth-layer throttling (anonymous pulls from shared GitHub-hosted runner IPs):
``toomanyrequests``, ``429`` on the OAuth token endpoint, ``unauthorized`` and
``authentication required`` across the four required jobs that pull from
Docker Hub (busybox-tests, python-tests, docker-build-ui,
docker-build-landing). Attempt 3 on the same head is green, so the class is
transient infra throttling, not a code failure.

The wrapper's own ``--self-test`` (run in the Lint job) pins the classifier
table for the verbatim instance snippets and the fake-pull behavior. These
pins follow the #2711 precedent and cover the corners that table does not
reach, plus the workflow wiring the self-test cannot scope per job:

- classifier corners beyond the self-test table: case-insensitivity, a bare
  ``429`` with no marker word, a marker buried in multiline output;
- the pinned retry schedule (attempts and pauses) -- exactly the values a
  silent edit to ``()`` would destroy by turning the wrapper into five
  instant attempts;
- delay-tuple guards (single-element reuse, empty tuple) through a fake pull;
- CLI contract of ``main()``: usage errors exit 2;
- wiring: every pulling job logs in (conditionally) before its first pull,
  pre-pulls through the wrapper before its consumer step, and neither step
  may swallow its failure.

Pure local runs, no network, no Docker daemon required.
"""

from __future__ import annotations

import sys
from pathlib import Path

import docker_pull_retry as wrapper
import yaml

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"

_FAKE_PULL = """\
import sys

mode, counter_path = sys.argv[1], sys.argv[2]
try:
    runs = int(open(counter_path).read())
except (OSError, ValueError):
    runs = 0
runs += 1
open(counter_path, "w").write(str(runs))

if mode == "transient-always":
    print("toomanyrequests: too many failed login attempts", flush=True)
    sys.exit(1)
print("Status: Downloaded newer image", flush=True)
"""


def _workflow() -> dict:
    return yaml.safe_load(CI_FILE.read_text(encoding="utf-8"))


def _steps(job: str) -> list[dict]:
    return _workflow()["jobs"][job]["steps"]


def _step_index(job: str, needle: str, *, key: str = "run") -> int:
    for index, step in enumerate(_steps(job)):
        if needle in str(step.get(key) or ""):
            return index
    raise AssertionError(f"{job}: no step with {needle!r} in {key}")


def test_classifier_corners_beyond_self_test_table():
    """Case-insensitive markers, a bare 429 and buried markers retry."""
    cases = [
        # Uppercase: the self-test table uses canonical case only.
        ("docker.io/library/alpine: UNAUTHORIZED", True),
        # Bare 429 with no marker word: only the status regex can catch it.
        (
            "unexpected status from POST request to https://auth.docker.io/token: 429",
            True,
        ),
        # Marker buried after an unrelated first line (multiline output).
        (
            "Trying to pull docker.io/library/alpine:3.24...\n"
            "error from registry: toomanyrequests: too many failed login attempts",
            True,
        ),
        # Permanent pull error with a 404: no marker, no 429 -- never retry.
        ("Error response from daemon: manifest unknown: 404 page not found", False),
    ]
    for text, expected_transient in cases:
        got = wrapper.classify_output(text)
        assert (got is not None) == expected_transient, (
            f"classify {text!r}: got {got!r}"
        )


def _run_fake_pull(tmp_path: Path, mode: str, *, delays: tuple[int, ...]):
    counter = tmp_path / "runs.txt"
    fake = tmp_path / "fake_docker.py"
    fake.write_text(_FAKE_PULL, encoding="utf-8")
    code = wrapper.pull_with_retries(
        "alpine:3.24",
        delays=delays,
        out=sys.stdout,
        pull_command=[sys.executable, str(fake), mode, str(counter)],
    )
    runs = int(counter.read_text(encoding="utf-8")) if counter.exists() else 0
    return code, runs


def test_default_retry_schedule_is_pinned():
    """Attempts and pauses are the mechanism: the pauses ride the window."""
    assert wrapper.MAX_ATTEMPTS == 5
    assert wrapper.DEFAULT_DELAYS == (20, 60, 150, 240)


def test_default_delays_reach_time_sleep_in_order(tmp_path: Path, monkeypatch):
    """The pinned pauses are actually slept, in order, between attempts.

    Pinning the constant alone leaves the path green under `delay = 0` or
    a dropped `time.sleep` -- five instant attempts. Recording the sleep
    calls closes that path.
    """
    slept: list[float] = []
    monkeypatch.setattr(wrapper.time, "sleep", slept.append)
    counter = tmp_path / "runs.txt"
    fake = tmp_path / "fake_docker.py"
    fake.write_text(_FAKE_PULL, encoding="utf-8")
    code = wrapper.pull_with_retries(
        "alpine:3.24",
        out=sys.stdout,
        pull_command=[sys.executable, str(fake), "transient-always", str(counter)],
    )
    assert code != 0
    assert slept == [20, 60, 150, 240]


def test_single_delay_reused_past_delays_tuple(tmp_path: Path):
    """delays=(0,) must not raise IndexError on later retry pauses."""
    code, runs = _run_fake_pull(tmp_path, "transient-always", delays=(0,))
    assert code != 0
    assert runs == wrapper.MAX_ATTEMPTS


def test_empty_delays_still_exhaust_at_max_attempts(tmp_path: Path):
    """delays=() means zero pauses, still exactly MAX_ATTEMPTS runs."""
    code, runs = _run_fake_pull(tmp_path, "transient-always", delays=())
    assert code != 0
    assert runs == wrapper.MAX_ATTEMPTS


def test_cli_usage_errors_exit_2():
    """No separator, no image and a command before ``--`` are usage errors."""
    assert wrapper.main([]) == 2
    assert wrapper.main(["--"]) == 2
    assert wrapper.main(["echo", "--", "alpine:3.24"]) == 2


# --- wiring: login + pre-pull order in the four pulling jobs -----------------

PULLING_JOBS = {
    "busybox-tests": {"first_pull": "docker run"},
    "python-tests": {"first_pull": "pytest scripts/tests"},
    "docker-build-ui": {"first_pull": "setup-buildx"},
    "docker-build-landing": {"first_pull": "setup-buildx"},
}


def _login_steps(job: str) -> list[dict]:
    return [
        step
        for step in _steps(job)
        if str(step.get("uses") or "").startswith("docker/login-action@")
    ]


def _first_pull_index(job: str) -> int:
    if PULLING_JOBS[job]["first_pull"] == "setup-buildx":
        return next(
            i
            for i, step in enumerate(_steps(job))
            if str(step.get("uses") or "").startswith("docker/setup-buildx-action@")
        )
    return _step_index(job, PULLING_JOBS[job]["first_pull"])


def _prepull_step(job: str) -> dict:
    prepulls = [
        step
        for step in _steps(job)
        if "docker_pull_retry.py -- " in str(step.get("run") or "")
    ]
    assert len(prepulls) == 1, f"{job}: expected one pre-pull step, got {len(prepulls)}"
    return prepulls[0]


def test_each_pulling_job_logs_in_before_its_first_pull():
    """One conditional Docker Hub login precedes the first pull in each job."""
    for job in PULLING_JOBS:
        steps = _steps(job)
        logins = _login_steps(job)
        assert len(logins) == 1, f"{job}: expected one login step, got {len(logins)}"
        login = logins[0]
        # secrets are not a legal `if` context: the gate reads the job env.
        assert login.get("if") == "env.DOCKERHUB_CREDENTIALS_SET == 'true'", job
        job_env = str(
            _workflow()["jobs"][job].get("env", {}).get("DOCKERHUB_CREDENTIALS_SET", "")
        )
        assert "secrets.DOCKERHUB_USERNAME" in job_env, job
        assert "secrets.DOCKERHUB_TOKEN" in job_env, job
        with_block = login.get("with") or {}
        assert with_block.get("username") == "${{ secrets.DOCKERHUB_USERNAME }}", job
        assert with_block.get("password") == "${{ secrets.DOCKERHUB_TOKEN }}", job
        assert steps.index(login) < _first_pull_index(job), (
            f"{job}: login must precede the first pull"
        )


def test_each_pulling_job_prepulls_before_its_consumer_fail_closed():
    """Pre-pull sits after the login and before the consumer step, fail-closed."""
    for job in PULLING_JOBS:
        steps = _steps(job)
        prepull = _prepull_step(job)
        login = _login_steps(job)[0]
        assert not prepull.get("continue-on-error"), f"{job}: pre-pull swallows failure"
        assert not login.get("continue-on-error"), f"{job}: login swallows failure"
        prepull_at = steps.index(prepull)
        assert steps.index(login) < prepull_at, f"{job}: login must precede pre-pull"
        assert prepull_at < _first_pull_index(job), (
            f"{job}: pre-pull must precede its consumer step"
        )


def _run_without_comments(step: dict) -> str:
    """Step run text with comment lines removed (decoys cannot satisfy pins)."""
    return "\n".join(
        line
        for line in str(step.get("run") or "").splitlines()
        if not line.lstrip().startswith("#")
    )


def test_busybox_and_python_prepulls_use_the_dockerfile_alpine_pin():
    """Both Alpine consumers derive the tag from the Dockerfile, guarded."""
    busybox_step = _steps("busybox-tests")[
        _step_index("busybox-tests", "docker_pull_retry.py -- ")
    ]
    assert '"$ALPINE_IMAGE"' in _run_without_comments(busybox_step)
    python_step = _steps("python-tests")[
        _step_index("python-tests", "docker_pull_retry.py -- ")
    ]
    python_run = _run_without_comments(python_step)
    assert "origa_ui/Dockerfile" in python_run, (
        "python pre-pull must derive the pin from the Dockerfile"
    )
    assert "/^FROM alpine:/" in python_run, (
        "python pre-pull must read the FROM alpine: line"
    )
    assert 'case "$image" in' in python_run, (
        "python pre-pull must guard the derived tag"
    )
    assert "alpine:*" in python_run, "python pre-pull guard must require an alpine: tag"
    assert "alpine:3." not in python_run, (
        "python pre-pull must not hardcode the Alpine version"
    )


def test_docker_jobs_retry_the_buildkit_image_before_setup_buildx():
    """Docker jobs wait-gate on the buildkit image setup-buildx will pull."""
    for job in ("docker-build-ui", "docker-build-landing"):
        run = str(_steps(job)[_step_index(job, "docker_pull_retry.py -- ")].get("run"))
        assert "moby/buildkit:buildx-stable-1" in run, job


def test_lint_job_runs_the_wrapper_self_test():
    """The Lint job pins the classifier table on every run_lint run."""
    lint_runs = "\n".join(str(s.get("run") or "") for s in _steps("lint"))
    assert "docker_pull_retry.py --self-test" in lint_runs
