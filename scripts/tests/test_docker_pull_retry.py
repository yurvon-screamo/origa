"""Pins for the Docker Hub pull retry wrapper and its CI wiring (uwuwu#2718).

Run 49898403699 on master head a34d355b reds the required gate on Docker Hub
auth-layer throttling (anonymous pulls from shared GitHub-hosted runner IPs):
``toomanyrequests``, ``429`` on the OAuth token endpoint, ``unauthorized`` and
``authentication required`` across the four required jobs that pull from
Docker Hub (busybox-tests, python-tests, docker-build-ui,
docker-build-landing). Attempt 3 on the same head is green, so the class is
transient infra throttling, not a code failure.

The wrapper script's own ``--self-test`` (run in the Lint job) pins the
classifier table; these pins cover the behavior corners and the workflow
wiring the self-test cannot scope per job:

- verbatim instance output lines classify transient; permanent pull errors
  and success output never do;
- a transient failure retries with the configured pauses and then succeeds
  or exhausts fail-closed; a permanent failure exits immediately;
- every Docker Hub pull in the required contour is preceded by the same
  conditional login step (skipped when the DOCKERHUB_* secrets are absent,
  so fork/dependabot runs keep today's anonymous behavior) and by a
  retry-wrapped pre-pull; neither step may swallow its failure.

Pure local runs, no network, no Docker daemon required.
"""

from __future__ import annotations

import sys
from pathlib import Path

import docker_pull_retry as wrapper
import yaml

REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"

# Verbatim failure snippets from run 49898403699 attempts 1-2 (uwuwu#2718).
INSTANCE_SNIPPETS = [
    'Head "https://registry-1.docker.io/v2/library/alpine/manifests/3.24": '
    "toomanyrequests: too many failed login attempts for username or IP address",
    "Error response from daemon: authentication required - "
    "incorrect username or password",
    "failed to fetch oauth token: unexpected status from POST request to "
    "https://auth.docker.io/token: 429 Too Many Requests",
    "alpine:3.24: unauthorized: incorrect username or password",
    'failed to resolve reference "docker.io/moby/buildkit:buildx-stable-1": '
    "429 Too Many Requests",
]

PERMANENT_SNIPPETS = [
    "Error response from daemon: manifest unknown: manifest unknown",
    "Error response from daemon: pull access denied for library/alpine, "
    "repository does not exist or may require 'docker login'",
    "Status: Downloaded newer image for alpine:3.24",
]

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
if mode == "transient-then-success" and runs == 1:
    print("unexpected status from POST request to "
          "https://auth.docker.io/token: 429 Too Many Requests", flush=True)
    sys.exit(1)
if mode == "permanent":
    print("manifest unknown: manifest unknown", flush=True)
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


def test_instance_throttle_output_classifies_transient():
    """Every verbatim throttle snippet from run 49898403699 retries."""
    for snippet in INSTANCE_SNIPPETS:
        marker = wrapper.classify_output(snippet)
        assert marker is not None, f"not transient: {snippet!r}"


def test_permanent_and_success_output_never_classifies_transient():
    """Manifest errors and success output fail closed without retry."""
    for snippet in PERMANENT_SNIPPETS:
        assert wrapper.classify_output(snippet) is None, snippet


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


def test_transient_failure_retries_then_succeeds(tmp_path: Path):
    """A throttle on the first pull retries once and exits 0."""
    code, runs = _run_fake_pull(tmp_path, "transient-then-success", delays=(0, 0))
    assert (code, runs) == (0, 2)


def test_persistent_throttle_exhausts_at_max_attempts_fail_closed(tmp_path: Path):
    """Endless throttling stops at MAX_ATTEMPTS with a nonzero exit."""
    code, runs = _run_fake_pull(tmp_path, "transient-always", delays=(0, 0, 0))
    assert code != 0
    assert runs == wrapper.MAX_ATTEMPTS


def test_permanent_failure_exits_immediately_without_retry(tmp_path: Path):
    """A permanent pull error propagates on the first attempt."""
    code, runs = _run_fake_pull(tmp_path, "permanent", delays=(0, 0, 0))
    assert code != 0
    assert runs == 1


def test_single_delay_reused_past_delays_tuple(tmp_path: Path):
    """delays=(0,) must not raise IndexError on later retry pauses."""
    code, runs = _run_fake_pull(tmp_path, "transient-always", delays=(0,))
    assert code != 0
    assert runs == wrapper.MAX_ATTEMPTS


def test_cli_usage_errors_exit_2():
    """No separator or no image after it is a usage error."""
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


def test_each_pulling_job_logs_in_before_its_first_pull():
    """One conditional Docker Hub login precedes the first pull in each job."""
    for job, spec in PULLING_JOBS.items():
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
        login_at = steps.index(login)
        if spec["first_pull"] == "setup-buildx":
            first_pull_at = next(
                i
                for i, step in enumerate(steps)
                if str(step.get("uses") or "").startswith("docker/setup-buildx-action@")
            )
        else:
            first_pull_at = _step_index(job, spec["first_pull"])
        assert login_at < first_pull_at, f"{job}: login must precede the first pull"


def test_each_pulling_job_prepulls_through_the_retry_wrapper():
    """The retry wrapper pre-pulls before the job's own pull, fail-closed."""
    for job in PULLING_JOBS:
        steps = _steps(job)
        prepulls = [
            step
            for step in steps
            if "docker_pull_retry.py -- " in str(step.get("run") or "")
        ]
        assert len(prepulls) == 1, f"{job}: expected one pre-pull step"
        assert not prepulls[0].get("continue-on-error"), (
            f"{job}: pre-pull swallows failure"
        )
        login = _login_steps(job)[0]
        assert not login.get("continue-on-error"), f"{job}: login swallows failure"
        prepull_at = steps.index(prepulls[0])
        assert steps.index(login) < prepull_at, f"{job}: login must precede pre-pull"


def test_busybox_and_python_prepulls_use_the_dockerfile_alpine_pin():
    """Both Alpine consumers pre-pull the production Dockerfile tag."""
    busybox_run = str(
        _steps("busybox-tests")[
            _step_index("busybox-tests", "docker_pull_retry.py -- ")
        ].get("run")
    )
    assert '"$ALPINE_IMAGE"' in busybox_run
    python_run = str(
        _steps("python-tests")[
            _step_index("python-tests", "docker_pull_retry.py -- ")
        ].get("run")
    )
    assert "origa_ui/Dockerfile" in python_run, (
        "python pre-pull must derive the pin from the Dockerfile"
    )


def test_docker_jobs_prepull_the_setup_buildx_buildkit_image():
    """Docker jobs pre-pull the buildkit image setup-buildx would fetch."""
    for job in ("docker-build-ui", "docker-build-landing"):
        run = str(_steps(job)[_step_index(job, "docker_pull_retry.py -- ")].get("run"))
        assert "moby/buildkit:buildx-stable-1" in run, job


def test_lint_job_runs_the_wrapper_self_test():
    """The Lint job pins the classifier table on every run_lint run."""
    lint_runs = "\n".join(str(s.get("run") or "") for s in _steps("lint"))
    assert "docker_pull_retry.py --self-test" in lint_runs
