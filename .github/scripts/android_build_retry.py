"""Retry wrapper for `cargo tauri android build` on transient Gradle resolution failures.

Gradle 8.14.3 already retries 429/408/5xx internally, but only within
seconds per operation (maxTentatives=3, initialBackoff=1000ms doubling);
after that the repository is disabled for the rest of the build, so a
minutes-long Maven Central 429 block still reds the required CI Gate.
This wrapper re-runs the whole build command when the failed log shows
a classified transient resolution failure (see `classify_lines`): either
the 429/408/5xx GET/status pair, or the summary `Could not find …`
missing form whose searched locations name an allowed host for the same
coordinate (a fresh build rechecks the network, so the retry recovers
when the remote side serves the module by then). The summary form cannot
tell a transient missing from a truly missing module — the latter also
retries up to the ceiling and still fails. Up to 3 attempts total with
30s/90s pauses. Any other outcome fails closed:
the child exit code is returned immediately, and exhaustion returns the
last attempt's code. No step weakening, no `|| true`.

Usage:
    python3 <this script> -- <build command...>
    python3 <this script> --self-test

Markers (`android-build-retry: attempt N/3`, retry reason, final
`::error::`) go to stdout only. The temp log used for classification
holds the child output verbatim, so markers never enter the pairing
window. The temp log is deleted on exit; classification streams it
line by line.
"""

from __future__ import annotations

from dataclasses import dataclass
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Iterable, TextIO

MAX_ATTEMPTS = 3
DEFAULT_DELAYS = (30, 90)
PAIRING_WINDOW = 5

ALLOWED_HOSTS = frozenset(
    {
        "repo.maven.apache.org",
        "repo1.maven.org",
        "plugins.gradle.org",
        "dl.google.com",
    }
)
TRANSIENT_CODES = frozenset({408, 429} | set(range(500, 600)))

REQUEST_RE = re.compile(r"Could not (?:GET|HEAD) 'https://(?P<host>[^/']+)/")
STATUS_RE = re.compile(r"Received status code (?P<code>\d{3}) from server")

SUMMARY_COORD_RE = re.compile(
    r"Could not find (?P<coord>[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+)\."
)
SEARCHED_HEADER = "Searched in the following locations:"
URL_RE = re.compile(r"https://(?P<host>[^/\s'\"]+)(?P<path>/[^\s'\"]*)")


def _segments_match(path: str, coordinate: str) -> bool:
    group, artifact, version = coordinate.split(":", 2)
    expected = [*group.split("."), artifact, version]
    segments = path.split("/")
    width = len(expected)
    return any(
        segments[i : i + width] == expected for i in range(len(segments) - width + 1)
    )


REPO_ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
WRAPPED_CALLSITES = {
    "_build-tauri.yml": 2,
    "ci.yml": 1,
    "seed-cache.yml": 1,
}
BUILD_COMMAND = "cargo tauri android build"
SCRIPT_NAME = "android_build_retry.py"


@dataclass(frozen=True)
class SummaryTransient:
    """Summary-form hit: a `Could not find <g:a:v>.` block whose searched
    locations include an allowed host URL for the same coordinate.

    No status code exists in this form (Gradle read the module as
    missing: a 404 per repository and/or an absence recorded in this
    build); a retry is a fresh build, which rechecks the network
    because a missing record from a past build is non-authoritative
    (age != 0), so the retry recovers when the remote side serves the
    artifact by then. The form cannot distinguish a transient missing
    from a truly missing module: a truly missing module also passes
    every rule and gets up to MAX_ATTEMPTS full builds before failing
    (accepted cost, still red). Each retry re-GETs the repositories.
    """

    host: str
    coordinate: str


def _verdict(code: int, host: str) -> tuple[int, str] | None:
    if code in TRANSIENT_CODES and host in ALLOWED_HOSTS:
        return (code, host)
    return None


def _same_line_pair(
    line: str, request: re.Match[str]
) -> tuple[bool, tuple[int, str] | None]:
    """(decided, verdict) for a status on the request line itself."""
    status = STATUS_RE.search(line, request.end())
    if status is None:
        return (False, None)
    return (True, _verdict(int(status.group("code")), request.group("host")))


def _window_step(
    line: str, pending_host: str, remaining: int
) -> tuple[tuple[int, str] | None, str | None, int]:
    """Advance the pairing window by one line: (verdict, pending, remaining)."""
    status = STATUS_RE.search(line)
    if status:
        return (_verdict(int(status.group("code")), pending_host), None, 0)
    remaining -= 1
    if remaining <= 0:
        return (None, None, 0)
    return (None, pending_host, remaining)


def _summary_step(
    line: str, coord: str | None, phase: int
) -> tuple[SummaryTransient | None, str | None, int]:
    """Advance the summary-form block by one line: (hit, coord, phase)."""
    match = SUMMARY_COORD_RE.search(line)
    if match:
        return (None, match.group("coord"), 1)
    if coord is None:
        return (None, None, 0)
    stripped = line.strip()
    if not stripped or stripped.startswith("Required by:"):
        return (None, None, 0)
    if phase == 1 and SEARCHED_HEADER in line:
        return (None, coord, 2)
    if phase == 2:
        for url in URL_RE.finditer(line):
            if url.group("host") in ALLOWED_HOSTS and _segments_match(
                url.group("path"), coord
            ):
                return (SummaryTransient(url.group("host"), coord), coord, phase)
    return (None, coord, phase)


def classify_lines(
    lines: Iterable[str],
) -> tuple[int, str] | SummaryTransient | None:
    """Return the first transient hit in log order, else None.

    Pair form — `(status, host)`: a request is a
    `Could not GET|HEAD 'https://<host>/...'` fragment. Its status is a
    `Received status code <code> from server` fragment on the same line
    after the request (the form Gradle prints in practice — see the
    verbatim #2670 fixtures below) or within the next PAIRING_WINDOW
    lines. The first status in the window decides the pair; a pair
    counts as transient only when the code is in TRANSIENT_CODES and
    the host is in ALLOWED_HOSTS. Permanent codes (401/403/404) never
    retry.

    Summary form — `SummaryTransient(host, coordinate)`: a
    `Could not find <g:a:v>.` line, then before the block terminator
    (`Required by:`, the next `Could not find`, a blank line, EOF) a
    `Searched in the following locations:` header, then a URL on an
    ALLOWED_HOSTS host whose path contains the same coordinate as
    consecutive segments (group dots become slashes). This is the
    missing verdict (404 per repository and/or absence recorded in
    this build) in place of a GET/status pair; a retry is a fresh
    build and rechecks the network. Accepted false negatives: no
    searched-locations header; the artifact-file form
    (`Could not find <file> (<g:a:v>).`); locations only on hosts
    outside ALLOWED_HOSTS; a foreign coordinate in the URL; a block
    terminated before any matching URL — all fail closed at once.
    """
    pending_host: str | None = None
    remaining = 0
    summary_coord: str | None = None
    summary_phase = 0
    for line in lines:
        hit, summary_coord, summary_phase = _summary_step(
            line, summary_coord, summary_phase
        )
        if hit is not None:
            return hit
        request = REQUEST_RE.search(line)
        if request:
            decided, verdict = _same_line_pair(line, request)
            if verdict is not None:
                return verdict
            if decided:
                pending_host = None
                continue
            pending_host = request.group("host")
            remaining = PAIRING_WINDOW
            continue
        if pending_host is None:
            continue
        verdict, pending_host, remaining = _window_step(line, pending_host, remaining)
        if verdict is not None:
            return verdict
    return None


def classify_file(log_path: Path) -> tuple[int, str] | SummaryTransient | None:
    with log_path.open(encoding="utf-8", errors="replace") as log:
        return classify_lines(log)


def run_once(command: list[str], log_path: Path, out: TextIO) -> int:
    with log_path.open("w", encoding="utf-8", errors="replace") as log:
        process = subprocess.Popen(
            command,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
        )
        assert process.stdout is not None
        for line in process.stdout:
            out.write(line)
            out.flush()
            log.write(line)
        return process.wait()


def run_with_retries(
    command: list[str],
    *,
    delays: tuple[int, ...] = DEFAULT_DELAYS,
    out: TextIO | None = None,
) -> int:
    out = sys.stdout if out is None else out
    with tempfile.NamedTemporaryFile(
        mode="w",
        encoding="utf-8",
        prefix="android-build-retry-",
        suffix=".log",
        delete=False,
    ) as handle:
        log_path = Path(handle.name)
    try:
        last_code = 0
        for attempt in range(1, MAX_ATTEMPTS + 1):
            print(
                f"android-build-retry: attempt {attempt}/{MAX_ATTEMPTS}",
                file=out,
                flush=True,
            )
            code = run_once(command, log_path, out)
            if code == 0:
                return 0
            last_code = code
            hit = classify_file(log_path)
            if hit is None:
                return code
            if isinstance(hit, SummaryTransient):
                reason = f"summary-form missing {hit.coordinate} from {hit.host}"
            else:
                status, host = hit
                reason = f"transient status {status} from {host}"
            if attempt == MAX_ATTEMPTS:
                print(
                    f"::error::android-build-retry: {reason} "
                    f"persisted after {MAX_ATTEMPTS} attempts",
                    file=out,
                    flush=True,
                )
                return code
            delay = delays[min(attempt - 1, len(delays) - 1)] if delays else 0
            print(
                f"android-build-retry: {reason}; retrying in {delay}s",
                file=out,
                flush=True,
            )
            time.sleep(delay)
        return last_code
    finally:
        log_path.unlink(missing_ok=True)


# --- self-test ------------------------------------------------------------

MAVEN2 = "https://repo.maven.apache.org/maven2"


def _pair(url: str, code: int, reason: str = "Too Many Requests") -> list[str]:
    return [
        f"Could not GET '{url}'.",
        f"Received status code {code} from server: {reason}",
    ]


# Verbatim lines from the failed attempt-1 log of instance #2670
# (job 153435548282): Gradle prints request and status on ONE line.
VERBATIM_2670 = [
    "> Could not GET 'https://repo.maven.apache.org/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom'. Received status code 429 from server: Too Many Requests",
    "> Could not GET 'https://repo.maven.apache.org/maven2/com/google/errorprone/error_prone_annotations/2.28.0/error_prone_annotations-2.28.0.pom'. Received status code 429 from server: Too Many Requests",
    "> Could not GET 'https://repo.maven.apache.org/maven2/org/apache/httpcomponents/httpclient/4.5.6/httpclient-4.5.6.pom'. Received status code 429 from server: Too Many Requests",
]


GOOGLE2 = "https://dl.google.com/dl/android/maven2"


def _summary_block(coord: str, searched: list[str], required_by: str) -> list[str]:
    path = "/".join(
        [
            coord.split(":")[0].replace(".", "/"),
            coord.split(":")[1],
            coord.split(":")[2],
        ]
    )
    lines = [
        f"   > Could not find {coord}.",
        "     Searched in the following locations:",
    ]
    lines += [
        f"       - {base}/{path}/{coord.split(':')[1]}-{coord.split(':')[2]}.pom"
        for base in searched
    ]
    lines += ["     Required by:", f"         {required_by}"]
    return lines


# Verbatim summary-form blocks from the failed attempt-1 log of instance
# #2730 (run 49864568003, job 153667571639): repositories read the lint
# chain as missing, so no GET/status pair exists anywhere in the log.
_GROOVY_2730 = "org.codehaus.groovy:groovy:3.0.22"
_EP_2730 = "com.google.errorprone:error_prone_annotations:2.28.0"
VERBATIM_2730 = (
    _summary_block(
        _GROOVY_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0",
    )
    + _summary_block(
        _EP_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools:common:31.11.0 > com.google.guava:guava:33.3.1-jre",
    )
    + _summary_block(
        _EP_2730,
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools.lint:lint:31.11.0 > com.android.tools.lint:lint-checks:31.11.0 > com.google.code.gson:gson:2.11.0",
    )
    + _summary_block(
        "org.apache.httpcomponents:httpclient:4.5.6",
        [GOOGLE2, MAVEN2],
        "project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0 > com.android.tools.lint:lint:31.11.0 > com.android.tools:sdklib:31.11.0 > org.apache.httpcomponents:httpmime:4.5.6",
    )
)


def _classifier_cases() -> list[
    tuple[str, list[str], tuple[int, str] | SummaryTransient | None]
]:
    host = "repo.maven.apache.org"
    groovy = _pair(f"{MAVEN2}/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom", 429)
    filler = ["> Task :tauri-plugin-deep-link:extractReleaseAnnotations"]
    groovy_path = "org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom"
    return [
        ("#2670 groovy 429 verbatim one-line", [VERBATIM_2670[0]], (429, host)),
        (
            "#2670 error_prone_annotations 429 verbatim one-line",
            [VERBATIM_2670[1]],
            (429, host),
        ),
        ("#2670 httpclient 429 verbatim one-line", [VERBATIM_2670[2]], (429, host)),
        (
            "same-line 404 pair is permanent",
            [
                f"> Could not GET '{MAVEN2}/org/example/gone/1.0/gone-1.0.pom'. "
                "Received status code 404 from server: Not Found"
            ],
            None,
        ),
        (
            "synthetic 503 maven central",
            _pair(
                f"{MAVEN2}/org/example/lib/1.0/lib-1.0.pom", 503, "Service Unavailable"
            ),
            (503, host),
        ),
        (
            "synthetic 429 plugins.gradle.org",
            _pair(
                "https://plugins.gradle.org/m2/org/example/plugin/1.0/plugin-1.0.pom",
                429,
            ),
            (429, "plugins.gradle.org"),
        ),
        (
            "HEAD 500 dl.google.com",
            [
                "Could not HEAD 'https://dl.google.com/android/repository/addons_list-5.xml'.",
                "Received status code 500 from server: Internal Server Error",
            ],
            (500, "dl.google.com"),
        ),
        (
            "window boundary: status on the 5th line after the request",
            [groovy[0]] + filler * 4 + [groovy[1]],
            (429, host),
        ),
        (
            "kotlin compile error with 429 in the line number",
            ["e: file:///app/src/main/java/Main.kt:429:12 Unresolved reference: foo"],
            None,
        ),
        (
            "404 pair is permanent",
            _pair(f"{MAVEN2}/org/example/gone/1.0/gone-1.0.pom", 404, "Not Found"),
            None,
        ),
        (
            "403 pair is permanent",
            _pair(f"{MAVEN2}/org/example/forbidden/1.0/x.pom", 403, "Forbidden"),
            None,
        ),
        (
            "401 pair is permanent",
            _pair(f"{MAVEN2}/org/example/unauth/1.0/x.pom", 401, "Unauthorized"),
            None,
        ),
        ("429 status without a preceding request", filler + [groovy[1]], None),
        (
            "window boundary: status on the 6th line after the request",
            [groovy[0]] + filler * 5 + [groovy[1]],
            None,
        ),
        (
            "429 from a host outside the allowlist",
            _pair("https://maven.example.com/m2/org/example/lib/1.0/lib-1.0.pom", 429),
            None,
        ),
        (
            "second pair wins after a permanent first pair",
            _pair(f"{MAVEN2}/org/example/gone/1.0/gone-1.0.pom", 404, "Not Found")
            + groovy,
            (429, host),
        ),
        (
            "#2730 all four summary blocks verbatim fragment",
            VERBATIM_2730,
            SummaryTransient("dl.google.com", _GROOVY_2730),
        ),
        (
            "#2730 groovy summary block alone",
            _summary_block(_GROOVY_2730, [GOOGLE2, MAVEN2], "project > lint-gradle"),
            SummaryTransient("dl.google.com", _GROOVY_2730),
        ),
        (
            "#2730 first error_prone summary block alone",
            _summary_block(_EP_2730, [GOOGLE2, MAVEN2], "project > guava"),
            SummaryTransient("dl.google.com", _EP_2730),
        ),
        (
            "#2730 second error_prone summary block alone",
            _summary_block(_EP_2730, [GOOGLE2, MAVEN2], "project > gson"),
            SummaryTransient("dl.google.com", _EP_2730),
        ),
        (
            "#2730 httpclient summary block alone",
            _summary_block(
                "org.apache.httpcomponents:httpclient:4.5.6",
                [GOOGLE2, MAVEN2],
                "project > httpmime",
            ),
            SummaryTransient(
                "dl.google.com", "org.apache.httpcomponents:httpclient:4.5.6"
            ),
        ),
        (
            "summary without the searched-locations header",
            [
                f"   > Could not find {_GROOVY_2730}.",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "summary URL only on a host outside the allowlist",
            _summary_block(
                _GROOVY_2730, ["https://maven.example.com/m2"], "project > x"
            ),
            None,
        ),
        (
            "summary URL carries a foreign coordinate",
            [
                f"   > Could not find {_GROOVY_2730}.",
                "     Searched in the following locations:",
                f"       - {MAVEN2}/org/example/other-lib/9.9/other-lib-9.9.pom",
                "     Required by:",
                "         project > x",
            ],
            None,
        ),
        (
            "summary URL only after the Required by terminator",
            [
                f"   > Could not find {_GROOVY_2730}.",
                "     Searched in the following locations:",
                "     Required by:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "searched-locations header without a preceding Could not find",
            [
                "     Searched in the following locations:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
        (
            "artifact-file summary form is outside the contract",
            [
                f"   > Could not find groovy-3.0.22.jar ({_GROOVY_2730}).",
                "     Searched in the following locations:",
                f"       - {MAVEN2}/{groovy_path}",
            ],
            None,
        ),
    ]


FAKE_BUILD = """\
import sys

mode, counter_path = sys.argv[1], sys.argv[2]
try:
    runs = int(open(counter_path).read())
except (OSError, ValueError):
    runs = 0
runs += 1
open(counter_path, "w").write(str(runs))

TRANSIENT = [
    "> Could not GET 'https://repo.maven.apache.org/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom'. Received status code 429 from server: Too Many Requests",
]
SUMMARY = [
    "   > Could not find org.codehaus.groovy:groovy:3.0.22.",
    "     Searched in the following locations:",
    "       - https://dl.google.com/dl/android/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom",
    "       - https://repo.maven.apache.org/maven2/org/codehaus/groovy/groovy/3.0.22/groovy-3.0.22.pom",
    "     Required by:",
    "         project :tauri-plugin-deep-link > com.android.tools.lint:lint-gradle:31.11.0",
]
HARD_ERROR = "e: file:///app/src/main/java/Main.kt:429:12 Unresolved reference: foo"

if mode == "transient-always" or (mode == "transient-then-success" and runs == 1):
    print("\\n".join(TRANSIENT), flush=True)
    sys.exit(1)
if mode == "summary-always" or (mode == "summary-then-success" and runs == 1):
    print("\\n".join(SUMMARY), flush=True)
    sys.exit(1)
if mode == "hard-failure":
    print(HARD_ERROR, flush=True)
    sys.exit(3)
print("fake build ok", flush=True)
"""


def _run_fake(mode: str) -> tuple[int, int, str]:
    import io

    with tempfile.TemporaryDirectory(prefix="android-build-retry-test-") as tmp:
        counter = Path(tmp) / "runs.txt"
        fake = Path(tmp) / "fake_build.py"
        fake.write_text(FAKE_BUILD, encoding="utf-8")
        out = io.StringIO()
        code = run_with_retries(
            [sys.executable, str(fake), mode, str(counter)],
            delays=(0, 0),
            out=out,
        )
        runs = int(counter.read_text(encoding="utf-8")) if counter.exists() else 0
        return code, runs, out.getvalue()


def _call_error(filename: str, line: str) -> str | None:
    script_at = line.find(SCRIPT_NAME)
    separator_at = line.find(f" -- {BUILD_COMMAND}")
    if script_at < 0 or separator_at < 0 or script_at > separator_at:
        return (
            f"wiring: {filename}: bare build call without the wrapper "
            f"on the same line: {line.strip()}"
        )
    return None


def _count_wrapped(filename: str, errors: list[str]) -> int:
    count = 0
    lines = (WORKFLOWS / filename).read_text(encoding="utf-8").splitlines()
    for line in lines:
        if line.lstrip().startswith("#") or BUILD_COMMAND not in line:
            continue
        count += 1
        if (error := _call_error(filename, line)) is not None:
            errors.append(error)
    return count


def _check_wiring() -> list[str]:
    errors: list[str] = []
    total = 0
    seen: set[str] = set()
    paths = sorted(WORKFLOWS.glob("*.yml")) + sorted(WORKFLOWS.glob("*.yaml"))
    for path in paths:
        filename = path.name
        seen.add(filename)
        count = _count_wrapped(filename, errors)
        total += count
        expected = WRAPPED_CALLSITES.get(filename)
        if expected is not None and count != expected:
            errors.append(
                f"wiring: {filename}: expected {expected} wrapped build call(s), found {count}"
            )
    for filename in WRAPPED_CALLSITES:
        if filename not in seen:
            errors.append(f"wiring: {filename} not found at {WORKFLOWS / filename}")
    if total != sum(WRAPPED_CALLSITES.values()):
        errors.append(
            f"wiring: expected {sum(WRAPPED_CALLSITES.values())} wrapped build calls in total"
        )
    return errors


def run_self_test() -> int:
    failures: list[str] = []

    def check(name: str, condition: bool, detail: str = "") -> None:
        if condition:
            print(f"ok: {name}")
        else:
            failures.append(name)
            print(f"FAIL: {name} {detail}".rstrip())

    for name, lines, expected in _classifier_cases():
        got = classify_lines(lines)
        check(f"classify: {name}", got == expected, f"(got {got!r}, want {expected!r})")

    behaviors = [
        ("success runs once", "success", 0, 1, ("attempt 1/3",), ("attempt 2/3",)),
        (
            "transient then success retries once",
            "transient-then-success",
            0,
            2,
            ("status 429", "attempt 2/3"),
            (),
        ),
        (
            "persistent transient exhausts at 3 attempts, nonzero exit",
            "transient-always",
            1,
            3,
            ("::error::",),
            (),
        ),
        (
            "non-transient failure exits immediately with the child code",
            "hard-failure",
            3,
            1,
            (),
            (),
        ),
        (
            "summary-form then success retries once",
            "summary-then-success",
            0,
            2,
            ("summary-form missing", "attempt 2/3"),
            (),
        ),
        (
            "persistent summary-form exhausts at 3 attempts, nonzero exit",
            "summary-always",
            1,
            3,
            ("::error::", "summary-form missing", "org.codehaus.groovy:groovy:3.0.22"),
            (),
        ),
    ]
    for name, mode, want_code, want_runs, wanted, banned in behaviors:
        code, runs, out = _run_fake(mode)
        passed = code == want_code and runs == want_runs
        passed = passed and all(text in out for text in wanted)
        passed = passed and all(text not in out for text in banned)
        check(f"behavior: {name}", passed, f"(code={code}, runs={runs})")

    for error in _check_wiring():
        check(error, False)
    if not failures:
        print(f"ok: wiring ({sum(WRAPPED_CALLSITES.values())} wrapped callsites)")

    if failures:
        print(f"android-build-retry self-test: FAIL ({len(failures)} failing check(s))")
        return 1
    print("android-build-retry self-test: PASS")
    return 0


def main(argv: list[str]) -> int:
    if argv[:1] == ["--self-test"]:
        return run_self_test()
    if "--" not in argv:
        print(f"usage: {SCRIPT_NAME} -- <command...>", file=sys.stderr)
        return 2
    split = argv.index("--")
    command = argv[split + 1 :]
    if split != 0 or not command:
        print(f"usage: {SCRIPT_NAME} -- <command...>", file=sys.stderr)
        return 2
    return run_with_retries(command)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
