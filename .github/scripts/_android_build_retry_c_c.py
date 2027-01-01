"""Part of _android_build_retry_c.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import TextIO
from android_build_retry_summary import SummaryTransient
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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

MAX_ATTEMPTS = 3

DEFAULT_DELAYS = (30, 90)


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


def _hit_reason(hit: tuple[int, str] | SummaryTransient) -> str:
    """Marker text for a classified hit: form + host (+ coordinate)."""
    if isinstance(hit, SummaryTransient):
        return f"summary-form missing {hit.coordinate} from {hit.host}"
    status, host = hit
    return f"transient status {status} from {host}"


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
            reason = _hit_reason(hit)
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
