"""Tester pins for the Android Gradle retry wrapper (uwuwu#2711).

The wrapper's own ``--self-test`` (run in the Lint job) already pins the
classifier table for the verbatim #2670 lines and the fake-command
behavior through ``run_with_retries``. These pins cover the contract
corners that table does not reach, in the pytest contour so the
python-tests job guards them too:

- transient code 408 and the 599/600 boundary, allowed host
  ``repo1.maven.org`` (both in ``TRANSIENT_CODES`` / ``ALLOWED_HOSTS``
  but absent from the self-test fixtures);
- pairing discipline: a status printed before the request on the same
  line, over plain http, or after a non-GET/HEAD verb never forms a pair;
- CLI contract of ``main()``: usage errors exit 2, a hard child failure
  propagates its code immediately;
- the single-element delays guard (``len(delays) < MAX_ATTEMPTS - 1``
  must reuse the last delay instead of raising ``IndexError``);
- temp-log cleanup: ``run_with_retries`` leaves no log file behind.

Pure local runs, no network.
"""

from __future__ import annotations

import sys
import tempfile
from pathlib import Path

import android_build_retry as wrapper
import android_build_retry_log_classifier as classifier
import android_build_retry_wiring as wiring

MAVEN2 = "https://repo.maven.apache.org/maven2"

_FAKE_BUILD = """\
import sys

mode, counter_path = sys.argv[1], sys.argv[2]
try:
    runs = int(open(counter_path).read())
except (OSError, ValueError):
    runs = 0
runs += 1
open(counter_path, "w").write(str(runs))

TRANSIENT = [
    "> Could not GET 'https://repo.maven.apache.org/maven2/"
    "org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom'. "
    "Received status code 429 from server: Too Many Requests",
]

if mode == "transient-always":
    print("\\n".join(TRANSIENT), flush=True)
    sys.exit(1)
print("fake build ok", flush=True)
"""


def _run_fake(tmp_path: Path, mode: str, *, delays: tuple[int, ...]) -> tuple[int, int]:
    counter = tmp_path / "runs.txt"
    fake = tmp_path / "fake_build.py"
    fake.write_text(_FAKE_BUILD, encoding="utf-8")
    code = wrapper.run_with_retries(
        [sys.executable, str(fake), mode, str(counter)],
        delays=delays,
        out=sys.stdout,
    )
    runs = int(counter.read_text(encoding="utf-8")) if counter.exists() else 0
    return code, runs


def test_classifier_transient_codes_beyond_self_test_table():
    """408, the 599 boundary and repo1.maven.org retry (absent fixtures)."""
    cases = [
        (
            [
                f"Could not GET '{MAVEN2}/org/example/lib/1.0/lib-1.0.pom'.",
                "Received status code 408 from server: Request Timeout",
            ],
            (408, "repo.maven.apache.org"),
        ),
        (
            [
                "Could not HEAD 'https://dl.google.com/android/addons.xml'.",
                "Received status code 408 from server: Request Timeout",
            ],
            (408, "dl.google.com"),
        ),
        (
            [
                f"Could not GET '{MAVEN2}/org/example/lib/1.0/lib-1.0.pom'.",
                "Received status code 599 from server: Unknown Error",
            ],
            (599, "repo.maven.apache.org"),
        ),
        (
            [
                "> Could not GET 'https://repo1.maven.org/maven2/"
                "org/example/lib/1.0/lib-1.0.pom'. "
                "Received status code 429 from server: Too Many Requests"
            ],
            (429, "repo1.maven.org"),
        ),
    ]
    for lines, expected in cases:
        got = classifier.classify_lines(lines)
        assert got == expected, f"classify {lines!r}: got {got!r}, want {expected!r}"


def test_classifier_code_boundaries_outside_transient_set_are_permanent():
    """600 (above 5xx) and 499 (below 5xx, not 408/429) never retry."""
    for code in (600, 499):
        lines = [
            f"Could not GET '{MAVEN2}/org/example/lib/1.0/lib-1.0.pom'.",
            f"Received status code {code} from server: Boundary",
        ]
        got = classifier.classify_lines(lines)
        assert got is None, f"status {code} paired as transient: {got!r}"


def test_status_before_request_on_same_line_does_not_pair():
    """A status printed before the request fragment is not its status."""
    lines = [
        f"Received status code 429 from server: Too Many Requests "
        f"Could not GET '{MAVEN2}/org/example/lib/1.0/lib-1.0.pom'."
    ]
    assert classifier.classify_lines(lines) is None


def test_non_get_head_request_verb_does_not_pair():
    """Only GET/HEAD request lines pair; a PUT line never forms a pair."""
    lines = [
        "Could not PUT 'https://repo.maven.apache.org/maven2/"
        "org/example/lib/1.0/lib-1.0.pom'. "
        "Received status code 429 from server: Too Many Requests"
    ]
    assert classifier.classify_lines(lines) is None


def test_plain_http_request_does_not_pair():
    """Only https request lines pair; http URLs are ignored entirely."""
    lines = [
        "Could not GET 'http://repo.maven.apache.org/maven2/"
        "org/example/lib/1.0/lib-1.0.pom'. "
        "Received status code 429 from server: Too Many Requests"
    ]
    assert classifier.classify_lines(lines) is None


def test_cli_usage_errors_exit_2():
    """No separator, empty command and args before ``--`` are usage errors."""
    assert wrapper.main([]) == 2
    assert wrapper.main(["--"]) == 2
    assert wrapper.main(["echo", "--", "hi"]) == 2


def test_cli_propagates_child_exit_codes_without_retry():
    """Success exits 0, a hard child failure exits with the child code."""
    assert wrapper.main(["--", sys.executable, "-c", "pass"]) == 0
    hard = [sys.executable, "-c", "import sys; sys.exit(3)"]
    assert wrapper.main(["--", *hard]) == 3


def test_single_delay_guard_reuses_last_delay(tmp_path: Path):
    """delays=(0,) must not raise IndexError on the second retry pause."""
    code, runs = _run_fake(tmp_path, "transient-always", delays=(0,))
    assert (code, runs) == (1, 3), f"code={code}, runs={runs}"


def test_empty_delays_still_exhaust_at_three_attempts(tmp_path: Path):
    """delays=() means zero pauses, still exactly MAX_ATTEMPTS runs."""
    code, runs = _run_fake(tmp_path, "transient-always", delays=())
    assert (code, runs) == (1, 3), f"code={code}, runs={runs}"


def test_temp_log_is_cleaned_up(tmp_path: Path, monkeypatch):
    """run_with_retries deletes its temp log in the finally path."""
    held = tmp_path / "held-tmp"
    held.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(held))

    code, runs = _run_fake(tmp_path, "transient-always", delays=(0, 0))

    assert (code, runs) == (1, 3), f"code={code}, runs={runs}"
    leftovers = sorted(p.name for p in held.glob("android-build-retry-*.log"))
    assert leftovers == [], f"temp logs left behind: {leftovers}"


def test_wiring_call_error_classification():
    """Wrapped one-line calls pass; bare or reversed calls are errors."""
    wrapped = (
        'python3 "$GITHUB_WORKSPACE/.github/scripts/android_build_retry.py"'
        " -- cargo tauri android build --debug --apk"
    )
    assert wiring.call_error("ci.yml", wrapped) is None

    bare = "run: cargo tauri android build --debug --apk"
    assert wiring.call_error("ci.yml", bare) is not None

    reversed_call = "x -- cargo tauri android build && python3 android_build_retry.py"
    assert wiring.call_error("ci.yml", reversed_call) is not None
