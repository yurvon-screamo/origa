"""Tests for ``build_kanji_components.py`` (uwuwu #3481): cutting KanjiVG trees
into stroke tiles, stroke frames and the release pin. Pure functions only; no
network, no corpus.
"""

from __future__ import annotations

import gzip
import hashlib

import pytest

import build_kanji_components as builder
import stroke_frames

NS = 'xmlns:kvg="http://kanjivg.tagaini.net"'
LEFT = '<path d="M10,10 C10,20 12,30 14,40"/>'
RIGHT = '<path d="M60,10c0,6.07-0.29,55.49-0.29,60.55"/>'


def key(char: str) -> str:
    return "%05x" % ord(char)


def entry(char: str, body: str) -> str:
    return (
        f'<kanji id="kvg:kanji_{ord(char):05x}">'
        f'<g kvg:element="{char}">{body}</g></kanji>'
    )


def release(*entries: str) -> bytes:
    header = f"<kanjivg {NS}>"
    return (header + "".join(entries) + "</kanjivg>").encode()


def release_gz(*entries: str) -> bytes:
    return gzip.compress(release(*entries))


def test_cut_keeps_direct_children_as_tiles() -> None:
    # 語 = 言 + 吾; 吾 is in the corpus, so it stays one tile.
    xml = release(
        entry(
            "語",
            f'<g kvg:element="言" kvg:position="left">{LEFT}</g>'
            f'<g kvg:element="吾" kvg:position="right">{RIGHT}</g>',
        )
    )
    root = builder.kanji_roots(xml)[key("語")]
    tiles = builder.cut(root, {"語", "言", "吾"})

    assert [tile.get(builder.KANJIVG_NS + "element") for tile in tiles] == ["言", "吾"]


def test_cut_splits_one_level_when_children_are_corpus_signs() -> None:
    # 吾 is outside the corpus and splits into 五 and 口; 言 is inside and stays.
    inside = (
        '<g kvg:element="五" kvg:position="top">' + LEFT + "</g>"
        '<g kvg:element="口" kvg:position="bottom">' + RIGHT + "</g>"
    )
    xml = release(
        entry(
            "語",
            f'<g kvg:element="言" kvg:position="left">{LEFT}</g>'
            f'<g kvg:element="吾" kvg:position="right">{inside}</g>',
        )
    )
    root = builder.kanji_roots(xml)[key("語")]
    tiles = builder.cut(root, {"語", "言", "五", "口"})

    elements = [tile.get(builder.KANJIVG_NS + "element") for tile in tiles]
    assert elements == ["言", "五", "口"]


def test_cut_does_not_split_when_a_child_is_outside_the_corpus() -> None:
    # 派 = 氵 + 𠂢; 𠂢 splits into strokes that are not corpus signs.
    kids = '<g kvg:element="丿">' + LEFT + '</g><g kvg:element="𠂉">' + RIGHT + "</g>"
    xml = release(
        entry(
            "派",
            f'<g kvg:element="氵" kvg:position="left">{LEFT}</g>'
            f'<g kvg:element="𠂢" kvg:position="right">{kids}</g>',
        )
    )
    root = builder.kanji_roots(xml)[key("派")]
    tiles = builder.cut(root, {"派", "氵", "丿"})

    elements = [tile.get(builder.KANJIVG_NS + "element") for tile in tiles]
    assert elements == ["氵", "𠂢"]


def test_cut_keeps_an_unnamed_group_whole() -> None:
    # 門 = two unnamed door leaves, each one tile.
    xml = release(
        entry(
            "門",
            f'<g kvg:position="left">{LEFT}</g><g kvg:position="right">{RIGHT}</g>',
        )
    )
    root = builder.kanji_roots(xml)[key("門")]
    tiles = builder.cut(root, {"門"})

    assert len(tiles) == 2
    assert all(tile.get(builder.KANJIVG_NS + "element") is None for tile in tiles)


def test_cut_does_not_recurse() -> None:
    # A split child's own child outside the corpus is not split again.
    grand = '<g kvg:element="厶">' + LEFT + "</g>"
    kid = '<g kvg:element="台" kvg:position="bottom">' + grand + "</g>"
    xml = release(
        entry(
            "始",
            f'<g kvg:element="女" kvg:position="left">{LEFT}</g>'
            f'<g kvg:element="台外" kvg:position="right">{kid}</g>',
        )
    )
    root = builder.kanji_roots(xml)[key("始")]
    tiles = builder.cut(root, {"始", "女", "台"})

    elements = [tile.get(builder.KANJIVG_NS + "element") for tile in tiles]
    assert elements == ["女", "台"]


def test_tile_of_keeps_strokes_verbatim_and_frames_the_curves() -> None:
    xml = release(entry("一", f'<g kvg:element="一">{LEFT}{RIGHT}</g>'))
    tile = builder.tile_of(builder.kanji_roots(xml)[key("一")][0])

    assert tile["e"] == "一"
    assert tile["p"] is None
    assert tile["s"] == [
        "M10,10 C10,20 12,30 14,40",
        "M60,10c0,6.07-0.29,55.49-0.29,60.55",
    ]
    # Control points bound the curves: x spans 10 to 60 (first control of the
    # relative cubic), y spans 10 to the end point 10 + 60.55.
    assert tile["b"] == [10.0, 10.0, 50.0, 60.5]


def test_path_points_reads_relative_lines_h_v_and_close() -> None:
    points = stroke_frames.path_points("M5,5h10v3l-2,-1z")

    assert points == [(5.0, 5.0), (15.0, 5.0), (15.0, 8.0), (13.0, 7.0), (13.0, 7.0)]


def test_build_dictionary_covers_the_corpus_and_leaves_missing_signs_tileless() -> None:
    xml = release(
        entry("語", f'<g kvg:element="言">{LEFT}</g>'),
        entry("言", f'<g kvg:element="言">{LEFT}</g>'),
    )
    roots = builder.kanji_roots(xml)

    dictionary = builder.build_dictionary(
        roots, ["語", "言", "人"], {"言": {"name": "речь"}}
    )

    assert dictionary["source"] == builder.SOURCE
    assert [tile["e"] for tile in dictionary["kanji"]["語"]["tiles"]] == ["言"]
    assert dictionary["kanji"]["人"] == {"tiles": [], "rest": []}
    assert dictionary["elements"] == {"言": {"name": "речь"}}
    assert builder.tile_distribution(dictionary) == [(0, 1), (1, 2)]


def test_rest_keeps_the_strokes_the_root_holds_itself() -> None:
    # A stroke of the kanji that belongs to no group is no tile; it is kept
    # as `rest`, so tiles plus rest are every stroke of the glyph (五 loses
    # two of its four strokes this way in the corpus).
    xml = release(
        entry("五", LEFT + '<g kvg:element="二" kvg:position="top">' + RIGHT + "</g>"),
    )
    roots = builder.kanji_roots(xml)
    root = roots[key("五")]

    tiles = builder.cut(root, {"五", "二"})
    assert [tile.get(builder.KANJIVG_NS + "element") for tile in tiles] == ["二"]
    assert builder.rest_of(root) == ["M10,10 C10,20 12,30 14,40"]
    every = [path.get("d", "") for path in root.iter() if path.tag == "path"]
    kept = [d for tile in tiles for d in builder.tile_of(tile)["s"]] + builder.rest_of(
        root
    )
    assert sorted(kept) == sorted(every)

    dictionary = builder.build_dictionary(roots, ["五"], {})
    assert dictionary["kanji"]["五"]["rest"] == ["M10,10 C10,20 12,30 14,40"]
    assert len(dictionary["kanji"]["五"]["tiles"]) == 1


def test_metadata_from_radicals_keeps_single_char_records_without_the_kanji_list() -> (
    None
):
    radicals = {
        "radicals": {
            "言": {
                "strokeCount": 7,
                "jlpt": "N5",
                "name": "Речь",
                "name_en": "Speech",
                "description": "слова",
                "description_en": None,
                "kanji": ["語", "話"],
            },
            "12": {"strokeCount": 1, "name": "broken"},
        }
    }

    elements = builder.metadata_from_radicals(radicals)

    assert elements == {
        "言": {
            "strokeCount": 7,
            "jlpt": "N5",
            "name": "Речь",
            "name_en": "Speech",
            "description": "слова",
        }
    }


def test_release_bytes_refuses_a_file_that_differs_from_the_pin(tmp_path) -> None:
    foreign = tmp_path / "kanjivg.xml.gz"
    foreign.write_bytes(release_gz(entry("一", '<g kvg:element="一">' + LEFT + "</g>")))

    with pytest.raises(SystemExit, match="sha256 .* differs from the pin"):
        builder.release_bytes(foreign)


def test_release_pin_names_the_pinned_release() -> None:
    assert builder.KANJIVG_URL.endswith(
        f"{builder.KANJIVG_RELEASE}/{builder.KANJIVG_FILE}"
    )
    assert len(builder.KANJIVG_SHA256) == hashlib.sha256().digest_size * 2
