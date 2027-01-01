"""Part of android_build_retry.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys
import tempfile
from pathlib import Path
from android_build_retry_fixtures import _classifier_cases
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _android_build_retry_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    REPO_ROOT,  # noqa: F401
    WORKFLOWS,  # noqa: F401
    WRAPPED_CALLSITES,  # noqa: F401
    BUILD_COMMAND,  # noqa: F401
    SCRIPT_NAME,  # noqa: F401
    _call_error,  # noqa: F401
    _count_wrapped,  # noqa: F401
    _check_wiring,  # noqa: F401
)
from _android_build_retry_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    PAIRING_WINDOW,  # noqa: F401
    TRANSIENT_CODES,  # noqa: F401
    REQUEST_RE,  # noqa: F401
    STATUS_RE,  # noqa: F401
    _verdict,  # noqa: F401
    _same_line_pair,  # noqa: F401
    _window_step,  # noqa: F401
    classify_lines,  # noqa: F401
    _pair_step,  # noqa: F401
    classify_file,  # noqa: F401
)
from _android_build_retry_c_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MAX_ATTEMPTS,  # noqa: F401
    DEFAULT_DELAYS,  # noqa: F401
    run_once,  # noqa: F401
    _hit_reason,  # noqa: F401
    run_with_retries,  # noqa: F401
)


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
