"""Pins of ``subset_landing_heading_fonts`` (the light JA/KO heading faces).

The run itself needs the pinned noto-cjk archives and is not exercised here;
what is pinned is its wiring: the light cut is derived from the same pinned
archive as the app's regular cut, and the stale files are recognised by the
exact ``-300-`` name shape (never by a prefix that would match ``-400-``).
"""

from __future__ import annotations

import pytest

import subset_landing_heading_fonts as subject
from font_sources import SOURCES


@pytest.mark.parametrize(("logical", "member"), subject.LIGHT_FACES)
def test_light_face_comes_from_the_pinned_regular_archive(
    logical: str, member: str
) -> None:
    source = subject._source(f"{logical}-400", member)
    regular = next(s for s in SOURCES if s.logical == f"{logical}-400")
    assert (source.url, source.sha256, source.archive) == (
        regular.url,
        regular.sha256,
        regular.archive,
    )
    assert source.extract_glob == member
    assert member.endswith("-Light.otf"), (
        "the member must be the light cut of the family"
    )


def test_every_light_face_has_a_regular_sibling_on_the_sources() -> None:
    regular = {s.logical for s in SOURCES}
    assert {f"{logical}-400" for logical, _ in subject.LIGHT_FACES} <= regular
