"""Summary-form detector for the Android Gradle retry wrapper.

Split out of ``android_build_retry.py`` (uwuwu#2730 review round 1):
the wrapper file carries the pair classifier, the retry loop and the
self-test; this module owns the summary-form half — the
``Could not find <g:a:v>.`` block whose searched locations include an
allowed-host URL for the same coordinate (the missing verdict Gradle
prints in place of a GET/status pair).

The wrapper imports ``ALLOWED_HOSTS`` from here so both forms share
one allowlist. Importing this module has no side effects.
"""

from __future__ import annotations

from dataclasses import dataclass
import re

ALLOWED_HOSTS = frozenset(
    {
        "repo.maven.apache.org",
        "repo1.maven.org",
        "plugins.gradle.org",
        "dl.google.com",
    }
)

SUMMARY_COORD_RE = re.compile(
    r"Could not find (?P<coord>[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+)\."
)
SEARCHED_HEADER = "Searched in the following locations:"
URL_RE = re.compile(r"https://(?P<host>[^/\s'\"]+)(?P<path>/[^\s'\"]*)")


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


def _segments_match(path: str, coordinate: str) -> bool:
    group, artifact, version = coordinate.split(":", 2)
    expected = [*group.split("."), artifact, version]
    segments = path.split("/")
    width = len(expected)
    return any(
        segments[i : i + width] == expected for i in range(len(segments) - width + 1)
    )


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
