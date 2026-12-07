"""Token surfaces and character spans from Tanaka B-lines.

A B-line token carries a dictionary base (often absent from the A-line), an
optional braced actual surface and an optional parenthesised reading. Forms
are searched from the cursor, then from zero; the longest form at the earliest
position wins, whether it is the base or the braced surface. A reading is
never a surface. A base inside the found surface contributes a second span,
so a word at that B-line boundary stays aligned.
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
    """Earliest surface from the cursor, then from zero; longest on a tie.

    Base and braced surface are checked in the same two-phase pass: a braced
    form may extend the base (一段 → 一段と) or be its strict prefix (エスカレーター
    → エスカレータ), so list order must not decide. On an equal start the longest
    surface wins. A retry from zero can locate a token behind the cursor; the
    cursor then follows it back.
    """
    for start in (cursor, 0):
        best: tuple[int, int] | None = None
        for surface in surfaces:
            if not surface:
                continue
            idx = ja.find(surface, start)
            if idx == -1:
                continue
            end = idx + len(surface)
            if best is None or idx < best[0] or (idx == best[0] and end > best[1]):
                best = (idx, end)
        if best is not None:
            return best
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
            # B-line declares the token through its base form; expose that
            # boundary as a second span (多数 inside 多数の, 体 inside 身体).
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
