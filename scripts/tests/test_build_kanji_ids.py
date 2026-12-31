"""Tests for ``build_kanji_ids.py`` (uwuwu #3447): assembling kanji → IDS from
Wikidata P5753 rows. Pure functions only; no network, no corpus.
"""

from __future__ import annotations

import pytest

from build_kanji_ids import (
    IDC_OPERATORS,
    assemble,
    drawable,
    glyph,
    sequences,
    well_formed,
)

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


def test_sequences_order_by_ordinal_and_skip_the_identity_element() -> None:
    assert sequences({(0, "持"), (3, "寺"), (1, "⿰"), (2, "扌")}) == ["⿰扌寺"]
    assert sequences({(0, "一")}) == [], "the bare kanji is not a decomposition"


def test_shared_ordinals_keep_only_the_combination_that_parses() -> None:
    # 島 (uwuwu #3447 review): Wikidata holds two decompositions without
    # the P518 key; gluing the lowest glyphs produced ⿹㇯鳥灬山, which the
    # client rejected.
    assert sequences({(1, "⿰"), (2, "彳"), (2, "扌"), (3, "寺")}) == [
        "⿰彳寺",
        "⿰扌寺",
    ]
    assert sequences({(1, "⿻"), (2, "丿")}) == [], (
        "力: one operand short of the operator"
    )


@pytest.mark.parametrize(
    ("ids", "expected"),
    [
        ("⿰扌寺", True),
        ("⿰⿱言五口", True),
        ("⿲王白王", True),
        ("⿻丿", False),
        ("⿰扌寺余", False),
        ("⿰扌", False),
    ],
)
def test_well_formed_is_the_client_arity_rule(ids: str, expected: bool) -> None:
    assert well_formed(ids) is expected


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


def test_assemble_keeps_only_variants_that_parse() -> None:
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

    assert ids == {"寺": "⿱寺寺"}, (
        "the two-element variant is one operand short of ⿰, so only the "
        "three-element main sequence is well formed"
    )


def test_every_ids_operator_is_recognised() -> None:
    assert len(IDC_OPERATORS) == 12


def test_a_record_without_operators_is_leaf_text_not_a_sequence() -> None:
    # A bare leaf is a complete tree for the arity rule; assemble still
    # rejects it because it does not open with an operator.
    assert well_formed("寺") is True
    assert sequences(set()) == []


def test_drawable_drops_records_with_a_tile_the_font_cannot_draw() -> None:
    glyphs = set("持扌寺言五口")
    ids = {"持": "⿰扌寺", "語": "⿰言吾", "見": "⿰目𠃌"}

    kept = drawable(ids, glyphs)

    assert kept == {"持": "⿰扌寺"}, "語 needs 吾, 見 needs a SIP stroke"


def test_drawable_without_a_font_keeps_every_record() -> None:
    ids = {"見": "⿰目𠃌"}

    assert drawable(ids, None) == ids
