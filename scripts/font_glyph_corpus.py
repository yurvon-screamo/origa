"""The glyph corpus the CJK subsets are built from.

Wholesale ranges (kana, punctuation, ASCII) always; kanji and hangul
only where the CDN content actually uses them, so the subsets stay
bounded to the app's real vocabulary. Reference-only files
(CORPUS_EXCLUDE) are skipped. A missing extra-corpus glob aborts: a
renamed locale file must not silently shrink the hangul subset.
"""

from __future__ import annotations

import sys
from collections.abc import Iterable
from pathlib import Path

from _cdn_corpus import corpus_dir
from font_sources import CACHE_DIR

PROJECT_ROOT = Path(__file__).resolve().parent.parent
CDN_DIR = corpus_dir()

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
# Ranges included wholesale into the corpus (small, always needed).
WHOLESALE_RANGES: tuple[range, ...] = (
    range(0x3000, 0x3040),  # CJK symbols and punctuation
    range(0x3040, 0x3100),  # Hiragana + katakana
    range(0xFF00, 0xFFEF + 1),  # Halfwidth/Fullwidth forms
    range(0x0020, 0x007F),  # ASCII
    # Hangul Compatibility Jamo (ㅋㅋ, ㅡㅡ …). U+3130/U+313F/U+3140 are
    # unassigned in Unicode — no font carries them, so only assigned
    # subranges go in wholesale (the cmap invariant checks exact coverage).
    range(0x3131, 0x313E + 1),
    range(0x3141, 0x318E + 1),
)

# Hangul ranges collected into the corpus (used-syllable subsetting keeps the
# KR font small; the full U+AC00-D7AF block is ~11k glyphs).
HANGUL_RANGES: tuple[tuple[int, int], ...] = (
    (0x1100, 0x11FF + 1),  # Hangul Jamo
    (0x3131, 0x313E + 1),  # Hangul Compatibility Jamo (assigned)
    (0x3141, 0x318E + 1),  # Hangul Compatibility Jamo (assigned)
    (0xAC00, 0xD7A4),  # Hangul Syllables
)


def _is_hangul(codepoint: int) -> bool:
    return any(start <= codepoint < end for start, end in HANGUL_RANGES)


# Text outside cdn/ that the UI renders: the Korean locale and the KO/VI
# Locale sources scanned for hangul on top of the cdn/ content (the
# merged cdn/ data itself — vocab chunks, phrase translations, grammar
# overlay — now carries the bulk of the hangul corpus).
EXTRA_CORPUS_GLOBS: tuple[str, ...] = ("origa_ui/locales/ko.json",)

# Kanji ranges: only codepoints actually present in cdn/ content are kept,
# otherwise the full ~20k ideograph block would defeat subsetting.
KANJI_RANGES: tuple[tuple[int, int], ...] = (
    (0x2E80, 0x2FE0),  # CJK Radicals Supplement (component labels, uwuwu #3481)
    (0x2F00, 0x2FE0),  # Kangxi Radicals
    (0x31C0, 0x31E4),  # CJK Strokes (IDS stroke components)
    (0x3400, 0x4DC0),  # CJK Unified Ideographs Extension A
    (0x4E00, 0x9FFF + 1),  # CJK Unified Ideographs
    (0xF900, 0xFAFF + 1),  # CJK Compatibility Ideographs
)
# Components outside these ranges (the SIP, U+20000+) are not in the JP
# subset: a tile is drawn by its strokes (uwuwu #3481), and its label
# degrades to "?" on the client.


def _is_kanji(codepoint: int) -> bool:
    return any(start <= codepoint < end for start, end in KANJI_RANGES)


# Files whose kanji are reference data (the retired radical -> every kanji
# sharing it list), not text the UI renders; including them would bloat the
# subset to ~12k glyphs. The components dictionary is NOT excluded: its
# element characters are rendered as text (contrast labels, uwuwu #3481).
CORPUS_EXCLUDE: frozenset[str] = frozenset({"dictionary/radicals.json"})


def extract_cjk_corpus() -> set[int]:
    """Build the glyph set for Noto subsetting.

    Wholesale ranges (kana, punctuation, ASCII) are included in full since they
    are small and always relevant. Kanji are added only when actually present in
    the cdn/ content, so the subset stays bounded to the app's real vocabulary.
    Reference-only files (see CORPUS_EXCLUDE) are skipped.
    """
    corpus: set[int] = set()
    for r in WHOLESALE_RANGES:
        corpus.update(r)

    for json_path in CDN_DIR.rglob("*.json"):
        rel = json_path.relative_to(CDN_DIR).as_posix()
        if rel in CORPUS_EXCLUDE:
            continue
        try:
            text = json_path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for ch in text:
            # Kanji feeds the JP subset; hangul now lives in the CDN data
            # itself (vocab chunks, phrase translations, grammar overlays)
            # and feeds the KR subset — collecting only from the locale and
            # the translation overlays would ship a tofu-prone font.
            if _is_kanji(ord(ch)) or _is_hangul(ord(ch)):
                corpus.add(ord(ch))

    for pattern in EXTRA_CORPUS_GLOBS:
        matches = sorted(PROJECT_ROOT.glob(pattern))
        if not matches:
            # These are pinned in-repo files: a missing match means the
            # locale/overlay was renamed and the hangul corpus would silently
            # shrink — fail loudly instead of shipping a tofu-prone subset.
            sys.exit(f"Hangul corpus glob matched nothing: {pattern}")
        for path in matches:
            try:
                text = path.read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError) as e:
                sys.exit(f"Failed to read hangul corpus source {path}: {e}")
            for ch in text:
                if _is_hangul(ord(ch)):
                    corpus.add(ord(ch))
    return corpus


def write_corpus_file(
    codepoints: Iterable[int], filename: str = "cjk_corpus.txt"
) -> Path:
    corpus_path = CACHE_DIR / filename
    chars = "".join(chr(c) for c in sorted(codepoints))
    corpus_path.write_text(chars, encoding="utf-8")
    return corpus_path
