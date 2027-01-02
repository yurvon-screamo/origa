"""Pointing the app at the produced fonts: ranges, preload links, manifest.

unicode_for_kind picks the --unicodes range per source kind.
sync_preload_links rewrites the content-hash filenames in index.html —
the drift behind the font-404 incidents — anchored to quoted attribute
values so plain text mentions survive. update_cdn_manifest refreshes
the FONTS block of end2end/cdn-manifest.txt.
"""

from __future__ import annotations

import re
import sys
from collections.abc import Iterable
from pathlib import Path

PROJECT_ROOT = Path(__file__).resolve().parent.parent
CDN_MANIFEST = PROJECT_ROOT / "end2end" / "cdn-manifest.txt"
UI_INDEX_HTML = PROJECT_ROOT / "origa_ui" / "index.html"

LATIN_UNICODES = "U+0000-007F,U+00A0-00FF,U+2000-206F,U+20A0-20CF,U+2100-214F"
# Cyrillic Supplement + Extended-A/B/C + Hryvnia sign. Cormorant Garamond and
# IBM Plex Mono ship these glyphs; subsetting them in keeps Cyrillic UI text
# from falling back to a system font (see ADR-030).
CYRILLIC_UNICODES = "U+0400-052F,U+1C80-1C88,U+20B4,U+2DE0-2DFF,U+A640-A69F"
# Latin-Extended (diacritics for Vietnamese/EA langs). Noto Sans is the UI
# body font and must render Vietnamese loanwords / IPA; IBM Plex Mono keeps
# the same ranges for the mono role (code, technical data).
LATIN_EXTENDED_UNICODES = "U+0100-017F,U+1E00-1EFF"
LATIN_CYRILLIC_UNICODES = (
    f"{LATIN_UNICODES},{LATIN_EXTENDED_UNICODES},{CYRILLIC_UNICODES}"
)


def unicode_for_kind(kind: str) -> str:
    """Pick the `--unicodes` range for a non-CJK source.

    Cormorant Garamond and IBM Plex Mono both ship Cyrillic (and IBM Plex Mono
    adds Latin-Extended for Vietnamese), so they share the Latin+Cyrillic range
    (see ADR-030). Plain Latin-only fonts would fall back to the base range.
    """
    if kind in ("latin_cyrillic_variable", "latin_cyrillic_vietnamese_static"):
        return LATIN_CYRILLIC_UNICODES
    if kind == "latin_cyrillic_vietnamese_variable":
        # Body font (uwuwu#2118): LATIN_CYRILLIC_UNICODES stops Latin-Extended
        # at U+017F, which drops the Vietnamese letters ơ/ư (U+01A0-01A1,
        # U+01AF-01B0, Latin Extended-B). The gwfh vietnamese range lists them
        # explicitly; mirror that here so the VI locale never falls back.
        return LATIN_CYRILLIC_UNICODES + ",U+01A0-01A1,U+01AF-01B0"
    return LATIN_UNICODES


def sync_preload_links(
    font_files: Iterable[str], index_html: Path = UI_INDEX_HTML
) -> list[str]:
    """Point index.html font links at the freshly produced woff2 names.

    The preload <link> in index.html carries a content-hash filename that no
    other tooling rewrites — the drift behind the font-404 incidents (June
    2026 CI, Nov 2026 prod). For each produced ``fonts/<logical>-<sha8>.woff2``,
    rewrite quoted-attribute references to the same logical name carrying a
    different hash. The match is anchored to quoted attribute values, so plain
    text mentions survive; the 8-hex constraint keeps sibling logical names
    intact (``cormorant-garamond`` never matches ``cormorant-garamond-italic-…``).

    Returns the rewritten filenames; empty when nothing changed.
    """
    if not index_html.is_file():
        sys.exit(f"Font link sync target is missing: {index_html}")
    html = index_html.read_text(encoding="utf-8")

    updated: list[str] = []
    for font_relative in font_files:
        final_name = Path(font_relative).name
        logical = final_name.rsplit("-", 1)[0]
        pattern = re.compile(
            rf'(?P<pre>"[^"]*/){re.escape(logical)}-[0-9a-f]{{8}}\.woff2(?P<post>")'
        )
        new_html = pattern.sub(rf"\g<pre>{final_name}\g<post>", html)
        if new_html != html:
            updated.append(final_name)
            html = new_html
    if updated:
        index_html.write_text(html, encoding="utf-8")
    return updated


def update_cdn_manifest(font_relative: Iterable[str]) -> None:
    start_marker = "# FONTS-START"
    end_marker = "# FONTS-END"
    original = (
        CDN_MANIFEST.read_text(encoding="utf-8").splitlines()
        if CDN_MANIFEST.is_file()
        else []
    )

    marker_count = sum(
        1 for line in original if line.strip() in (start_marker, end_marker)
    )
    if marker_count == 1:
        sys.exit(
            f"{CDN_MANIFEST} has a lone FONTS marker; remove the stray marker or "
            "pair START/END before regenerating."
        )

    outside: list[str] = []
    in_block = False
    for line in original:
        if line.strip() == start_marker:
            in_block = True
            continue
        if line.strip() == end_marker:
            in_block = False
            continue
        if not in_block:
            outside.append(line)

    block = [start_marker, *sorted(font_relative), end_marker]
    body = "\n".join(outside).rstrip()
    content = (
        body + "\n\n" + "\n".join(block) + "\n" if body else "\n".join(block) + "\n"
    )
    CDN_MANIFEST.write_text(content, encoding="utf-8")
