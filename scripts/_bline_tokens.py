"""Token surfaces and character spans from Tanaka B-lines.

A B-line token carries a dictionary base (often absent from the A-line), an
optional braced actual surface and an optional parenthesised reading. The
surface is the base when it occurs in the sentence, otherwise the braced
form; a reading is never a surface.
"""

from __future__ import annotations

import re

RE_TOKEN_GROUPS = re.compile(r"[\(\{\[]")


def _locate_token(ja: str, surfaces: list[str], cursor: int) -> tuple[int, int] | None:
    """First surface occurrence in the sentence: from the cursor, then from zero.

    A retry from zero can locate a token behind the cursor; the cursor then
    moves backwards with it. That is intentional: the 685-token tail of a
    Tanaka sentence still aligns to the real surface order.
    """
    for start in (cursor, 0):
        for surface in surfaces:
            if surface and (idx := ja.find(surface, start)) != -1:
                return idx, idx + len(surface)
    return None


def bline_token_spans(ja: str, line: str) -> list[tuple[int, int]]:
    """Character spans of token surfaces in the A-line sentence.

    A token that is not found gets no span. Bases carry a trailing ``~`` when
    Tanaka marks them as non-headwords; it is stripped before lookup.
    """
    spans: list[tuple[int, int]] = []
    cursor = 0
    for token in line.split():
        base = RE_TOKEN_GROUPS.split(token)[0].rstrip("~")
        surfaces = [base] + re.findall(r"\{([^}]*)\}", token)
        found = _locate_token(ja, surfaces, cursor)
        if found is not None:
            spans.append(found)
            cursor = found[1]
    return spans


def spans_align(start: int, end: int, spans: list[tuple[int, int]]) -> bool:
    """Whether both span endpoints coincide with endpoints of token spans.

    Characters between the endpoints need not be covered by tokens; Tanaka
    tokenisation is incomplete (proper names are often skipped entirely).
    """
    return start in {s for s, _ in spans} and end in {e for _, e in spans}
