"""Tester pins for the summary-form classifier of the Android retry
wrapper (uwuwu#2730).

The wrapper's own ``--self-test`` (Lint job) carries the verbatim
fixtures and the fake-command behavior table. These pins put the same
production path — ``android_build_retry.classify_lines`` and
``run_with_retries`` — into the pytest contour, covering contract
corners the self-test table does not reach:

- the real job 153667571639 log line shape with GitHub timestamp
  prefixes and indentation (the classifier runs on a raw downloaded
  log, not on pre-trimmed lines);
- location-list ordering: a disallowed host first, an allowed host with
  the matching coordinate later;
- exact segment matching: a version segment must equal the coordinate's
  version, not a prefix of another version;
- block terminators: a blank line and a following ``Could not find``
  line reset the block before a matching URL appears;
- a URL printed before the searched-locations header is ignored;
- the artifact-file form stays outside the contract (fail closed);
- a permanent pair before a summary block still retries on the summary
  (first recognized transient wins), while the pair form keeps its
  literal ``(status, host)`` return before any summary fragment;
- behavior through ``run_with_retries``: summary-then-success retries
  once with the form, host and coordinate in the marker; persistent
  summary exhausts at 3 attempts with an ``::error::`` naming them.

Pure local runs, no network.
"""

from __future__ import annotations

import io
import sys
from pathlib import Path

import android_build_retry as wrapper
import android_build_retry_log_classifier as classifier
from android_build_retry_summary import SummaryTransient

COORD = "org.codehaus.groovy:groovy:3.0.22"
COORD_PATH = "org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom"
MAVEN2 = "https://repo.maven.apache.org/maven2"
GOOGLE2 = "https://dl.google.com/dl/android/maven2"

# Line shape of job 153667571639 (run 49864568003 attempt 1): GitHub
# prefixes every logged line with the UTC timestamp (timestamps
# illustrative, message text verbatim).
_REAL_PREFIX_LINES = [
    "2026-12-16T18:11:33.3989239Z    > Could not find org.codehaus.groovy:groovy:3.0.22.",
    "2026-12-16T18:11:33.3989649Z      Searched in the following locations:",
    f"2026-12-16T18:11:33.3989905Z        - {GOOGLE2}/{COORD_PATH}",
    f"2026-12-16T18:11:33.3990121Z        - {MAVEN2}/{COORD_PATH}",
    "2026-12-16T18:11:33.3992986Z      Required by:",
    "2026-12-16T18:11:33.3992986Z          project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0",
]


def test_real_log_lines_with_timestamp_prefix_classify_as_summary():
    got = classifier.classify_lines(_REAL_PREFIX_LINES)
    assert got == SummaryTransient("dl.google.com", COORD), got


def test_summary_matches_allowed_url_after_disallowed_host():
    lines = [
        f"   > Could not find {COORD}.",
        "     Searched in the following locations:",
        f"       - https://maven.example.com/m2/{COORD_PATH}",
        f"       - {MAVEN2}/{COORD_PATH}",
        "     Required by:",
        "         project > x",
    ]
    got = classifier.classify_lines(lines)
    assert got == SummaryTransient("repo.maven.apache.org", COORD), got


def test_summary_version_segment_must_match_exactly():
    lines = [
        f"   > Could not find {COORD}.",
        "     Searched in the following locations:",
        f"       - {MAVEN2}/org/codehaus/groovy/groovy/3.0.220/groovy-3.0.220.pom",
        "     Required by:",
        "         project > x",
    ]
    assert classifier.classify_lines(lines) is None


def test_summary_block_terminates_on_blank_line():
    lines = [
        f"   > Could not find {COORD}.",
        "     Searched in the following locations:",
        "",
        f"       - {MAVEN2}/{COORD_PATH}",
    ]
    assert classifier.classify_lines(lines) is None


def test_summary_block_resets_on_next_could_not_find():
    lines = [
        f"   > Could not find {COORD}.",
        "   > Could not find org.example.later:lib:1.0.",
        "     Searched in the following locations:",
        f"       - {MAVEN2}/{COORD_PATH}",
        "     Required by:",
        "         project > x",
    ]
    assert classifier.classify_lines(lines) is None


def test_summary_url_before_header_is_ignored():
    lines = [
        f"   > Could not find {COORD}.",
        f"       - {MAVEN2}/{COORD_PATH}",
        "     Searched in the following locations:",
        "     Required by:",
        "         project > x",
    ]
    assert classifier.classify_lines(lines) is None


def test_artifact_file_form_is_outside_the_contract():
    lines = [
        "   > Could not find groovy-3.0.22.jar (org.codehaus.groovy:groovy:3.0.22).",
        "     Searched in the following locations:",
        f"       - {MAVEN2}/{COORD_PATH}",
    ]
    assert classifier.classify_lines(lines) is None


def test_permanent_pair_before_summary_still_retries_on_summary():
    lines = [
        f"> Could not GET '{MAVEN2}/org/example/gone/1.0/gone-1.0.pom'. "
        "Received status code 404 from server: Not Found",
        *_REAL_PREFIX_LINES,
    ]
    got = classifier.classify_lines(lines)
    assert got == SummaryTransient("dl.google.com", COORD), got


def test_pair_form_return_stays_literal_before_summary_fragment():
    lines = [
        f"> Could not GET '{MAVEN2}/{COORD_PATH}'. "
        "Received status code 429 from server: Too Many Requests",
        *_REAL_PREFIX_LINES,
    ]
    got = classifier.classify_lines(lines)
    assert got == (429, "repo.maven.apache.org"), got


_FAKE_SUMMARY_BUILD = """\
import sys

mode, counter_path = sys.argv[1], sys.argv[2]
try:
    runs = int(open(counter_path).read())
except (OSError, ValueError):
    runs = 0
runs += 1
open(counter_path, "w").write(str(runs))

SUMMARY = [
    "   > Could not find org.codehaus.groovy:groovy:3.0.22.",
    "     Searched in the following locations:",
    "       - https://dl.google.com/dl/android/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom",
    "       - https://repo.maven.apache.org/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom",
    "     Required by:",
    "         project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0",
]

if mode == "summary-always" or (mode == "summary-then-success" and runs == 1):
    print("\\n".join(SUMMARY), flush=True)
    sys.exit(1)
print("fake build ok", flush=True)
"""


def _run_fake_summary(tmp_path: Path, mode: str) -> tuple[int, int, str]:
    counter = tmp_path / "runs.txt"
    fake = tmp_path / "fake_summary_build.py"
    fake.write_text(_FAKE_SUMMARY_BUILD, encoding="utf-8")
    out = io.StringIO()
    code = wrapper.run_with_retries(
        [sys.executable, str(fake), mode, str(counter)],
        delays=(),
        out=out,
    )
    runs = int(counter.read_text(encoding="utf-8")) if counter.exists() else 0
    return code, runs, out.getvalue()


def test_summary_then_success_retries_once(tmp_path: Path):
    code, runs, out = _run_fake_summary(tmp_path, "summary-then-success")
    assert (code, runs) == (0, 2), f"code={code}, runs={runs}, out={out}"
    assert (
        "summary-form missing org.codehaus.groovy:groovy:3.0.22 from dl.google.com"
        in out
    )
    assert "attempt 2/3" in out
    assert "::error::" not in out


def test_persistent_summary_exhausts_three_attempts(tmp_path: Path):
    code, runs, out = _run_fake_summary(tmp_path, "summary-always")
    assert code != 0
    assert runs == 3, f"runs={runs}, out={out}"
    assert "::error::android-build-retry: summary-form missing " in out
    assert "org.codehaus.groovy:groovy:3.0.22 from dl.google.com persisted" in out
