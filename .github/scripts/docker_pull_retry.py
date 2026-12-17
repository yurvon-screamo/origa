"""Retry wrapper for `docker pull` on transient Docker Hub throttling.

Run 49898403699 (uwuwu#2718) reded the required CI Gate on master head
a34d355b: anonymous pulls from shared GitHub-hosted runner IPs hit the
Docker Hub auth layer (`toomanyrequests`, `429` on the OAuth token
endpoint, `unauthorized` / `authentication required`) in busybox-tests,
python-tests and both docker-build jobs, while attempt 3 on the same head
went green. This wrapper re-runs one `docker pull` when the pull output
carries a classified throttle marker (see `classify_output`), up to 5
attempts with 20s/60s/150s/240s pauses. Any other outcome fails closed:
a permanent pull error (manifest unknown, access denied) returns the
child exit code on the first attempt, and exhaustion returns the last
attempt's code. No step weakening, no `|| true`.

Call sites pre-pull the image before the step that consumes it. For
`docker run` consumers (busybox-tests, the python-tests fixture) the
image is then local and the consumer never touches Docker Hub. For the
docker-build jobs the pre-pull is only a wait-gate: setup-buildx-action
performs its own hard `docker pull moby/buildkit:buildx-stable-1` (its
internal retry covers timeouts/5xx, not 429/auth refusals -- the exact
instance failure), so the pre-pull's pauses ride out the throttle
window and the action's pull lands after it clears. That action pull,
the buildx bootstrap pull behind it and the FROM pulls inside the
build stay uncovered by this wrapper -- the login step is their
protection. The pause budget before the fifth attempt is 470s plus the
attempt durations: a throttle window shorter than that budget is ridden
out, a longer one is not -- that residual stays a manual
`gh run rerun --failed`. (The instance's attempts 2->3 gap was 8m34s,
an upper bound on its window, not proof this budget covers it.)

Usage:
    python3 <this script> -- <image> [<image>...]
    python3 <this script> --self-test

Markers (`docker-pull-retry: attempt N/5`, final `::error::`) go to
stdout only; the child's pull output is streamed verbatim first.
"""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import TextIO

MAX_ATTEMPTS = 5
DEFAULT_DELAYS = (20, 60, 150, 240)

SCRIPT_NAME = "docker_pull_retry.py"
REPO_ROOT = Path(__file__).resolve().parents[2]
CI_FILE = REPO_ROOT / ".github" / "workflows" / "ci.yml"
PREPULL_CALLSITES = 4

# Throttle markers, verbatim from run 49898403699 (uwuwu#2718): the
# `toomanyrequests` registry refusal, the OAuth-token 429, and the
# auth-layer refusals an anonymous pull gets while throttled
# (`unauthorized` / `authentication required` / wrong-password text with
# no credentials presented). A genuinely wrong login lands on the same
# strings and simply retries to exhaustion before failing -- slower
# diagnostics, same red verdict. Permanent errors (manifest unknown,
# repository does not exist) carry none of these markers.
TRANSIENT_MARKERS = (
    "toomanyrequests",
    "too many failed login attempts",
    "too many requests",
    "failed to fetch oauth token",
    "authentication required",
    "unauthorized",
    "incorrect username or password",
)
STATUS_429_RE = re.compile(r"\b429\b")


def classify_output(text: str) -> str | None:
    """Return the throttle marker found in pull output, else None."""
    lowered = text.lower()
    for marker in TRANSIENT_MARKERS:
        if marker in lowered:
            return marker
    if STATUS_429_RE.search(text):
        return "429"
    return None


def pull_once(command: list[str], out: TextIO) -> tuple[int, str]:
    """Run one pull, stream its output to `out`, return (code, output)."""
    process = subprocess.Popen(
        command,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        bufsize=1,
    )
    assert process.stdout is not None
    chunks: list[str] = []
    for line in process.stdout:
        out.write(line)
        out.flush()
        chunks.append(line)
    return process.wait(), "".join(chunks)


def pull_with_retries(
    image: str,
    *,
    delays: tuple[int, ...] = DEFAULT_DELAYS,
    out: TextIO | None = None,
    pull_command: list[str] | None = None,
) -> int:
    """Pull `image`, retrying only classified transient throttling."""
    out = sys.stdout if out is None else out
    prefix = ["docker", "pull"] if pull_command is None else pull_command
    last_code = 0
    for attempt in range(1, MAX_ATTEMPTS + 1):
        print(
            f"docker-pull-retry: attempt {attempt}/{MAX_ATTEMPTS} pull {image}",
            file=out,
            flush=True,
        )
        code, output = pull_once([*prefix, image], out)
        if code == 0:
            return 0
        last_code = code
        marker = classify_output(output)
        if marker is None:
            return code
        if attempt == MAX_ATTEMPTS:
            print(
                f"::error::docker-pull-retry: transient Docker Hub refusal ({marker}) "
                f"persisted after {MAX_ATTEMPTS} attempts pulling {image}",
                file=out,
                flush=True,
            )
            return code
        delay = delays[min(attempt - 1, len(delays) - 1)] if delays else 0
        print(
            f"docker-pull-retry: transient refusal ({marker}); retrying in {delay}s",
            file=out,
            flush=True,
        )
        time.sleep(delay)
    return last_code


def pull_images(images: list[str], *, delays: tuple[int, ...] = DEFAULT_DELAYS) -> int:
    """Pull each image in order; the first failure stops with its code."""
    for image in images:
        code = pull_with_retries(image, delays=delays)
        if code != 0:
            return code
    return 0


# --- self-test ---------------------------------------------------------------

# Verbatim failure snippets from run 49898403699 attempts 1-2 (uwuwu#2718).
VERBATIM_SNIPPETS = [
    'Head "https://registry-1.docker.io/v2/library/alpine/manifests/3.24": '
    "toomanyrequests: too many failed login attempts for username or IP address",
    "Error response from daemon: authentication required - "
    "incorrect username or password",
    "failed to fetch oauth token: unexpected status from POST request to "
    "https://auth.docker.io/token: 429 Too Many Requests",
    "docker: Error response from daemon: Head "
    '"https://registry-1.docker.io/v2/library/alpine/manifests/3.24": '
    "unauthorized: incorrect username or password",
    "Error response from daemon: error from registry: failed to resolve "
    'reference "docker.io/moby/buildkit:buildx-stable-1": failed to authorize: '
    "failed to fetch oauth token: unexpected status from POST request to "
    "https://auth.docker.io/token: 429 Too Many Requests",
]

PERMANENT_SNIPPETS = [
    "Error response from daemon: manifest unknown: manifest unknown",
    "Error response from daemon: pull access denied for library/alpine, "
    "repository does not exist or may require 'docker login'",
    "Status: Downloaded newer image for alpine:3.24",
]

FAKE_PULL = """\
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
    print("https://auth.docker.io/token: 429 Too Many Requests", flush=True)
    sys.exit(1)
if mode == "permanent":
    print("manifest unknown: manifest unknown", flush=True)
    sys.exit(1)
print("Status: Downloaded newer image", flush=True)
"""


def _run_fake(mode: str) -> tuple[int, int, str]:
    import io

    with tempfile.TemporaryDirectory(prefix="docker-pull-retry-test-") as tmp:
        counter = Path(tmp) / "runs.txt"
        fake = Path(tmp) / "fake_docker.py"
        fake.write_text(FAKE_PULL, encoding="utf-8")
        out = io.StringIO()
        code = pull_with_retries(
            "alpine:3.24",
            delays=(0, 0),
            out=out,
            pull_command=[sys.executable, str(fake), mode, str(counter)],
        )
        runs = int(counter.read_text(encoding="utf-8")) if counter.exists() else 0
        return code, runs, out.getvalue()


def _check_wiring() -> list[str]:
    errors: list[str] = []
    text = CI_FILE.read_text(encoding="utf-8")
    callsites = [
        line
        for line in text.splitlines()
        if f"{SCRIPT_NAME} -- " in line and not line.lstrip().startswith("#")
    ]
    if len(callsites) != PREPULL_CALLSITES:
        errors.append(
            f"wiring: expected {PREPULL_CALLSITES} pre-pull callsites in ci.yml, "
            f"found {len(callsites)}"
        )
    buildkit_callsites = [
        line
        for line in text.splitlines()
        if f"{SCRIPT_NAME} -- moby/buildkit:buildx-stable-1" in line
        and not line.lstrip().startswith("#")
    ]
    if len(buildkit_callsites) != 2:
        errors.append(
            "wiring: both docker-build jobs must pre-pull moby/buildkit:buildx-stable-1 "
            f"through the wrapper, found {len(buildkit_callsites)} callsite(s)"
        )
    if f"{SCRIPT_NAME} --self-test" not in text:
        errors.append("wiring: Lint job must run the docker_pull_retry self-test")
    return errors


def run_self_test() -> int:
    failures: list[str] = []

    def check(name: str, condition: bool, detail: str = "") -> None:
        if condition:
            print(f"ok: {name}")
        else:
            failures.append(name)
            print(f"FAIL: {name} {detail}".rstrip())

    for snippet in VERBATIM_SNIPPETS:
        check(
            f"classify transient: {snippet[:60]}", classify_output(snippet) is not None
        )
    for snippet in PERMANENT_SNIPPETS:
        check(f"classify permanent: {snippet[:60]}", classify_output(snippet) is None)

    behaviors = [
        ("success runs once", "success", 0, 1, ("attempt 1/5",), ("attempt 2/5",)),
        (
            "transient then success retries once",
            "transient-then-success",
            0,
            2,
            ("attempt 2/5",),
            ("::error::",),
        ),
        (
            "persistent transient exhausts fail-closed",
            "transient-always",
            1,
            MAX_ATTEMPTS,
            ("::error::",),
            (),
        ),
        ("permanent exits immediately", "permanent", 1, 1, (), ("attempt 2/5",)),
    ]
    for name, mode, want_code, want_runs, wanted, banned in behaviors:
        code, runs, output = _run_fake(mode)
        passed = code == want_code and runs == want_runs
        passed = passed and all(text in output for text in wanted)
        passed = passed and all(text not in output for text in banned)
        check(f"behavior: {name}", passed, f"(code={code}, runs={runs})")

    for error in _check_wiring():
        check(error, False)
    if not failures:
        print(f"ok: wiring ({PREPULL_CALLSITES} pre-pull callsites)")

    if failures:
        print(f"docker-pull-retry self-test: FAIL ({len(failures)} failing check(s))")
        return 1
    print("docker-pull-retry self-test: PASS")
    return 0


def main(argv: list[str]) -> int:
    if argv[:1] == ["--self-test"]:
        return run_self_test()
    if argv[:1] != ["--"] or len(argv) < 2:
        print(f"usage: {SCRIPT_NAME} -- <image> [<image>...]", file=sys.stderr)
        return 2
    return pull_images(argv[1:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
