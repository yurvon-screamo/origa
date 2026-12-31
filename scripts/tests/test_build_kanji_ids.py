"""Tests for ``build_kanji_ids.py`` (uwuwu #3447): assembling kanji → IDS from
Wikidata P5753 rows. Pure functions only; no network, no corpus.
"""

from __future__ import annotations

from build_kanji_ids import IDC_OPERATORS, assemble, glyph, sequence

LABELS = {
    "Q_LR": {"mul": "⿰"},
    "Q_HAND": {"ja": "扌", "mul": "扌"},
    "Q_STEP": {"mul": "彳"},
    "Q_TEMPLE": {"mul": "寺"},
    "Q_MULTI": {"mul": "十二"},
}


def row(qid: str, ordinal: int, part: str, group: str | None = None) -> dict:
    binding = {"value": f"http://www.wikidata.org/entity/{part}"}
    out = {
        "c": {"value": f"http://www.wikidata.org/entity/{qid}"},
        "ord": {"value": str(ordinal)},
        "part": binding,
    }
    if group is not None:
        out["grp"] = {"value": group}
    return out


def test_glyph_follows_the_label_language_priority_and_needs_one_character() -> None:
    assert glyph(LABELS, "Q_HAND") == "扌"
    assert glyph(LABELS, "Q_STEP") == "彳"
    assert glyph(LABELS, "Q_MULTI") is None, (
        "a multi-character label is not a component"
    )
    assert glyph(LABELS, "Q_MISSING") is None


def test_sequence_orders_by_ordinal_and_skips_the_identity_element() -> None:
    assert sequence({(0, "持"), (3, "寺"), (1, "⿰"), (2, "扌")}) == "⿰扌寺"
    assert sequence({(0, "一")}) is None, "the bare kanji is not a decomposition"


def test_sequence_breaks_a_shared_ordinal_by_the_lowest_code_point() -> None:
    assert sequence({(1, "⿰"), (2, "彳"), (3, "亍"), (3, "行")}) == "⿰彳亍"


def test_assemble_builds_the_main_sequence_and_drops_the_identity_record() -> None:
    ids = assemble(
        {
            "持": "http://www.wikidata.org/entity/Q_MOCHI",
            "一": "http://www.wikidata.org/entity/Q_ONE",
        },
        [
            row("Q_MOCHI", 0, "Q_SELF"),
            row("Q_MOCHI", 1, "Q_LR"),
            row("Q_MOCHI", 2, "Q_HAND"),
            row("Q_MOCHI", 3, "Q_TEMPLE"),
            row("Q_ONE", 0, "Q_ONE_LEAF"),
        ],
        {**LABELS, "Q_SELF": {"mul": "持"}, "Q_ONE_LEAF": {"mul": "一"}},
    )

    assert ids == {"持": "⿰扌寺"}, "一 has no record: it is a leaf"


def test_assemble_keeps_variants_apart_and_picks_the_shortest() -> None:
    statements = [
        row("Q_TEMPLE_K", 1, "Q_LR", "variant-b"),
        row("Q_TEMPLE_K", 2, "Q_SELF", "variant-b"),
        row("Q_TEMPLE_K", 1, "Q_TB"),
        row("Q_TEMPLE_K", 2, "Q_SELF"),
        row("Q_TEMPLE_K", 3, "Q_SELF"),
    ]
    ids = assemble(
        {"寺": "http://www.wikidata.org/entity/Q_TEMPLE_K"},
        statements,
        {**LABELS, "Q_TB": {"mul": "⿱"}, "Q_SELF": {"mul": "寺"}},
    )

    assert ids == {"寺": "⿰寺"}, (
        "the variant is a sequence of its own, and the shorter one wins"
    )


def test_every_ids_operator_is_recognised() -> None:
    assert len(IDC_OPERATORS) == 12


def test_sequence_without_ordinal_zero_is_still_a_sequence() -> None:
    assert sequence({(2, "寺"), (3, "寸")}) == "寺寸"
    assert sequence(set()) is None
