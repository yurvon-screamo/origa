"""Token surfaces and character spans from Tanaka B-lines.

A B-line token carries a dictionary base (often absent from the A-line), an
optional braced actual surface and an optional parenthesised reading. The
surface is the base when it occurs in the sentence, otherwise the braced
form; a reading is never a surface.
"""

from __future__ import annotations

import re

RE_TOKEN_GROUPS = re.compile(r"[\(\{\[]")
KANA_RE = re.compile(r"[\u3040-\u30ff]")
KANJI_RE = re.compile(r"[\u4e00-\u9fff]")


def bline_forms(line: str) -> set[str]:
    """Forms from one B-line: headwords + parenthesised readings + braced surfaces."""
    forms: set[str] = set()
    for tok in line.split():
        base = RE_TOKEN_GROUPS.split(tok)[0]
        if base:
            forms.add(base)
        for match in re.finditer(r"\(([^)]*)\)|\{([^}]*)\}", tok):
            value = match.group(1) or match.group(2)
            if value:
                forms.add(value)
    return forms


def bline_ruby(line: str) -> list[list[str]]:
    """[kanji, reading] pairs from one B-line (UI ruby seed)."""
    ruby: list[list[str]] = []
    for tok in line.split():
        base = RE_TOKEN_GROUPS.split(tok)[0]
        if not base or not (KANA_RE.search(base) or KANJI_RE.search(base)):
            continue
        match = re.search(r"\(([^)]*)\)", tok)
        if match:
            reading = match.group(1)
            # Tanaka id artifacts (`で(2028980)`) are not readings.
            if any(ch.isdigit() for ch in reading) or reading.startswith("#"):
                continue
            ruby.append([base, reading])
    return ruby


def _locate_token(ja: str, surfaces: list[str], cursor: int) -> tuple[int, int] | None:
    """Braced actual surface first, searched from the cursor and then from zero.

    A dictionary base can be a prefix of the braced surface (一段 inside 一段と)
    or occur elsewhere in the sentence (輝く before 輝き). Checking the base first
    would truncate or misplace the span. A retry from zero can locate a token
    behind the cursor; the cursor then follows it back.
    """
    for surface in reversed(surfaces):
        if not surface:
            continue
        for start in (cursor, 0):
            idx = ja.find(surface, start)
            if idx != -1:
                return idx, idx + len(surface)
    return None


def bline_token_spans(ja: str, line: str) -> list[tuple[int, int]]:
    """Character spans of token surfaces in the A-line sentence.

    A token that is not found gets no span. Bases carry a trailing ``~`` when
    Tanaka marks them as non-headwords; it is stripped before lookup. When the
    dictionary base occurs inside the full surface (多数 inside 多数の), both
    spans are returned so a shorter word at that position stays aligned.
    """
    spans: list[tuple[int, int]] = []
    cursor = 0
    for token in line.split():
        base = RE_TOKEN_GROUPS.split(token)[0].rstrip("~")
        surfaces = [base] + re.findall(r"\{([^}]*)\}", token)
        found = _locate_token(ja, surfaces, cursor)
        if found is not None:
            spans.append(found)
            # A dictionary base inside the full surface is a legitimate shorter
            # word (多数 inside 多数の); keep both endpoints available.
            if base and base != ja[found[0] : found[1]]:
                base_at = ja.find(base, found[0], found[1])
                if base_at != -1:
                    spans.append((base_at, base_at + len(base)))
            cursor = found[1]
    return spans


def spans_align(start: int, end: int, spans: list[tuple[int, int]]) -> bool:
    """Whether both span endpoints coincide with endpoints of token spans.

    Characters between the endpoints need not be covered by tokens; Tanaka
    tokenisation is incomplete (proper names are often skipped entirely).
    """
    return start in {s for s, _ in spans} and end in {e for _, e in spans}
