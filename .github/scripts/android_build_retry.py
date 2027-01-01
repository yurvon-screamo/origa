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

import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Iterable, TextIO

from android_build_retry_fixtures import _classifier_cases
from android_build_retry_summary import ALLOWED_HOSTS, SummaryTransient, _summary_step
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
from _android_build_retry_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MAX_ATTEMPTS,  # noqa: F401
    DEFAULT_DELAYS,  # noqa: F401
    run_once,  # noqa: F401
    _hit_reason,  # noqa: F401
    run_with_retries,  # noqa: F401
    FAKE_BUILD,  # noqa: F401
    _run_fake,  # noqa: F401
    run_self_test,  # noqa: F401
)


# --- self-test ------------------------------------------------------------

# Classifier fixtures live in android_build_retry_fixtures.py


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
