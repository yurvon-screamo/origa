"""Glyph-coverage invariants of the generated font set, fail-loud.

The bug-report kanji, representative kana, the full RU alphabet and
VI diacritics, and every hangul glyph the corpus uses must be present
in the produced faces. A failure means the corpus scan or the subset
ranges regressed — generation stops instead of shipping tofu.
"""

from __future__ import annotations

import sys
from pathlib import Path

from font_glyph_corpus import HANGUL_RANGES

# Glyphs the font set MUST render: the bug-report kanji (must use Japanese
# forms), representative kana, and CJK punctuation. A failed assertion means
# the corpus scan or subset dropped coverage the app depends on.
MUST_HAVE = "食海語難挨拶あア。、「」ー"
# Cyrillic glyphs the UI body font MUST render now that Cormorant + IBM Plex
# Mono subsets include Cyrillic (ADR-030); Noto Sans (body font since
# uwuwu#2118) is checked against the same alphabet below. A failed assertion
# means the subset unicode range regressed and Cyrillic UI text would fall
# back to a system font.
CYRILLIC_MUST_HAVE = (
    "АаБбВвГгДдЕеЁёЖжЗзИиЙйКкЛлМмНнОоПпРрСсТтУуФфХхЦцЧчШшЩщЪъЫыЬьЭэЮюЯя"
)
# Vietnamese diacritics the body font MUST render (VI locale). The class
# "body font lacks glyphs for a locale" is closed fail-loud at generation,
# not by a runtime fallback. The sample spans precomposed vowels across the
# U+1EA0 block plus Latin-Extended letters.
VIET_MUST_HAVE = "ăâđêôơưếạọ"


def _require_glyphs(face: Path, required: str, label: str) -> None:
    """Fail loud when one generated face lacks any of `required` glyphs."""
    from fontTools.ttLib import TTFont

    cmap = TTFont(face).getBestCmap()
    missing = [c for c in required if ord(c) not in cmap]
    if missing:
        sys.exit(f"{label}: {missing} missing from {face.name}")


def _used_hangul(corpus: set[int]) -> set[int]:
    return {
        cp for cp in corpus if any(start <= cp < end for start, end in HANGUL_RANGES)
    }


def verify_glyph_coverage(fonts_out: Path, corpus: set[int]) -> None:
    from fontTools.ttLib import TTFont

    noto = next(fonts_out.glob("noto-sans-jp-400-*.woff2"))
    _require_glyphs(noto, MUST_HAVE, "Coverage regression")
    print(f"Coverage OK: {len(MUST_HAVE)} must-have glyphs present in {noto.name}")

    # Body-font invariant (uwuwu#2118): BOTH generated Noto Sans faces —
    # normal and italic — must carry the full RU alphabet and the VI
    # diacritic sample. Cycle over every file of each logical, not next():
    # a single-file check would silently pass with the italic face broken.
    for logical in ("noto-sans-latin", "noto-sans-italic"):
        files = sorted(fonts_out.glob(f"{logical}-*.woff2"))
        if not files:
            sys.exit(f"Coverage regression: no generated file for {logical}")
        for face in files:
            _require_glyphs(face, CYRILLIC_MUST_HAVE, "Cyrillic coverage regression")
            _require_glyphs(face, VIET_MUST_HAVE, "Vietnamese coverage regression")
            print(
                f"Cyrillic+Vietnamese coverage OK in {face.name} "
                f"({len(CYRILLIC_MUST_HAVE)} + {len(VIET_MUST_HAVE)} glyphs)"
            )

    mono = next(fonts_out.glob("ibm-plex-mono-400-*.woff2"))
    _require_glyphs(mono, CYRILLIC_MUST_HAVE, "Cyrillic coverage regression")
    print(
        f"Cyrillic coverage OK: {len(CYRILLIC_MUST_HAVE)} must-have glyphs present in {mono.name}"
    )

    # Hangul invariant: every hangul char the UI/overlays actually use must be
    # in the KR subset's cmap. The corpus is derived from the same sources, so
    # a failure here means the subset was generated against stale corpus data
    # (e.g. new KO strings landed but the font was not regenerated).
    kr = next(fonts_out.glob("noto-sans-kr-400-*.woff2"))
    kr_cmap = TTFont(kr).getBestCmap()
    used_hangul = _used_hangul(corpus)
    hangul_missing = [chr(cp) for cp in sorted(used_hangul) if cp not in kr_cmap]
    if hangul_missing:
        sample = "".join(hangul_missing[:40])
        sys.exit(
            f"Hangul coverage regression: {len(hangul_missing)} used glyphs missing "
            f"from {kr.name} (sample: {sample}); regenerate fonts after KO text changes"
        )
    print(f"Hangul coverage OK: {len(used_hangul)} used glyphs present in {kr.name}")
