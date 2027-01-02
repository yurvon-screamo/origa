"""Log classifier for the Android build retry wrapper.

Reads a build log and names the first failure that a fresh build can
recover from: a transient HTTP status from an allowed Maven host (the
pair form, here) or a "Could not find" summary block (the summary form,
in android_build_retry_summary). Anything else is None, and the wrapper
returns the child's exit code at once.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import Iterable

from android_build_retry_summary import ALLOWED_HOSTS, SummaryTransient, _summary_step

PAIRING_WINDOW = 5

TRANSIENT_CODES = frozenset({408, 429} | set(range(500, 600)))

REQUEST_RE = re.compile(r"Could not (?:GET|HEAD) 'https://(?P<host>[^/']+)/")
STATUS_RE = re.compile(r"Received status code (?P<code>\d{3}) from server")

TransientHit = tuple[int, str] | SummaryTransient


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


def classify_lines(
    lines: Iterable[str],
) -> tuple[int, str] | SummaryTransient | None:
    """Return the first transient hit in log order, else None.

    Pair form — `(status, host)`: a request is a
    `Could not GET|HEAD 'https://<host>/...'` fragment. Its status is a
    `Received status code <code> from server` fragment on the same line
    after the request (the form Gradle prints in practice — see the
    verbatim #2670 fixtures in android_build_retry_fixtures) or within
    the next PAIRING_WINDOW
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
        verdict, pending_host, remaining = _pair_step(line, pending_host, remaining)
        if verdict is not None:
            return verdict
    return None


def _pair_step(
    line: str, pending_host: str | None, remaining: int
) -> tuple[tuple[int, str] | None, str | None, int]:
    """Advance the pair-form window by one line.

    (verdict, pending_host, remaining): a request line either decides
    on the spot (same-line status) or opens a PAIRING_WINDOW window;
    any other line advances an open window via `_window_step`.
    """
    request = REQUEST_RE.search(line)
    if request:
        decided, verdict = _same_line_pair(line, request)
        if verdict is not None:
            return (verdict, None, 0)
        if decided:
            return (None, None, 0)
        return (None, request.group("host"), PAIRING_WINDOW)
    if pending_host is None:
        return (None, None, remaining)
    return _window_step(line, pending_host, remaining)


def classify_file(log_path: Path) -> tuple[int, str] | SummaryTransient | None:
    with log_path.open(encoding="utf-8", errors="replace") as log:
        return classify_lines(log)
