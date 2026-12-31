"""Pin: every constructor tile of the shipped IDS data is drawable.

The kanji constructor shows IDS components as tiles; a component with
no glyph in the shipped JP + tiles subsets renders as an empty square
the learner cannot tell from its neighbours (uwuwu #3447 review round
1, High). `scripts/build_kanji_ids.py` filters records by the same
cmaps at build time; this test is the tripwire when either side drifts
(a font regenerated without the tiles, a record written by hand).
"""

from __future__ import annotations

import json

import pytest
from fontTools.ttLib import TTFont

from _cdn_corpus import corpus_dir

OPERATORS = set("⿰⿱⿲⿳⿴⿵⿶⿷⿸⿹⿺⿻")


def _font_codepoints(pattern: str) -> set[int]:
    codepoints: set[int] = set()
    for face in sorted((corpus_dir() / "fonts").glob(pattern)):
        codepoints |= set(TTFont(face).getBestCmap())
    return codepoints


def test_every_ids_component_is_drawable_by_the_shipped_fonts() -> None:
    ids_path = corpus_dir() / "dictionary" / "kanji_ids.json"
    if not ids_path.is_file():
        pytest.skip("local corpus not seeded")
    jp = _font_codepoints("noto-sans-jp-400-*.woff2")
    tiles = _font_codepoints("origa-han-basic-*.woff2") | _font_codepoints(
        "origa-han-extra-*.woff2"
    )
    if not jp:
        pytest.skip("JP font subset not in the local corpus")

    records = json.loads(ids_path.read_text(encoding="utf-8"))["ids"]
    undrawable = {
        kanji: sorted(
            {ch for ch in seq if ch not in OPERATORS and ord(ch) not in jp | tiles}
        )
        for kanji, seq in records.items()
    }
    undrawable = {k: v for k, v in undrawable.items() if v}
    assert not undrawable, f"tiles no shipped font can draw: {undrawable}"
    assert len(records) >= 2000, "the constructor class shrank unexpectedly"
