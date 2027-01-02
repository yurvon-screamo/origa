"""Tier rule of the kanji and grammar step marking (uwuwu#3164)."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from _step_marking import (
    MarkingError,
    boundary_report,
    mark_grammar,
    mark_kanji,
    split_sizes,
    step_name,
    validate_step,
)


def kanji(count: int, jlpt: str = "N5", first: int = 0x4E00) -> list[dict]:
    # used_in descending, then reversed input to prove the sort
    entries = [
        {"kanji": chr(first + index), "jlpt": jlpt, "used_in": count - index}
        for index in range(count)
    ]
    return list(reversed(entries))


def rules(levels: list[str]) -> list[dict]:
    return [
        {
            "rule_id": f"r{index}",
            "level": level,
            "content": {"Russian": {"title": f"правило {index}"}},
        }
        for index, level in enumerate(levels)
    ]


def test_split_sizes_spreads_the_remainder_over_the_first_tiers() -> None:
    assert split_sizes(0) == [0, 0, 0]
    assert split_sizes(6) == [2, 2, 2]
    assert split_sizes(80) == [27, 27, 26]
    assert split_sizes(170) == [57, 57, 56]
    assert split_sizes(1135) == [379, 378, 378]
    with pytest.raises(MarkingError):
        split_sizes(3, 0)


def test_step_name_and_validation() -> None:
    assert step_name("B1", 2) == "B1-2"
    assert step_name("C2", 1) == "C2"
    with pytest.raises(MarkingError):
        step_name("A1", 4)
    validate_step("A1-1")
    validate_step("C2")
    with pytest.raises(MarkingError):
        validate_step("N5")
    with pytest.raises(MarkingError):
        validate_step("C1-4")


def test_kanji_tiers_follow_used_in_descending_within_the_jlpt_band() -> None:
    marked = mark_kanji(kanji(6, "N3") + kanji(4, "N1", first=0x4E10))
    # N3 -> B1: the most frequent third first.
    assert [marked[chr(0x4E00 + index)] for index in range(6)] == ["B1-1"] * 2 + [
        "B1-2"
    ] * 2 + ["B1-3"] * 2
    # N1 -> C1, remainder to the first tiers: 2, 1, 1.
    assert [marked[chr(0x4E10 + index)] for index in range(4)] == [
        "C1-1",
        "C1-1",
        "C1-2",
        "C1-3",
    ]
    assert not any(step.startswith("C2") for step in marked.values())


def test_kanji_ties_break_by_code_point() -> None:
    tied = [
        {"kanji": character, "jlpt": "N5", "used_in": 5}
        for character in ("乙", "甲", "丁")
    ]
    marked = mark_kanji(tied)
    # 丁 U+4E01 < 乙 U+4E59 < 甲 U+7532
    assert marked == {"丁": "A1-1", "乙": "A1-2", "甲": "A1-3"}


def test_grammar_tiers_follow_file_order_within_the_jlpt_band() -> None:
    marked = mark_grammar(rules(["N5", "N4", "N5", "N5", "N4"]))
    assert marked == {
        "r0": "A1-1",
        "r2": "A1-2",
        "r3": "A1-3",
        "r1": "A2-1",
        "r4": "A2-2",
    }


def test_overrides_replace_a_step_and_reject_unknown_items() -> None:
    marked = mark_kanji(kanji(3), {"\u4e00": "A1-3"})
    assert marked["\u4e00"] == "A1-3"
    with pytest.raises(MarkingError):
        mark_kanji(kanji(3), {"あ": "A1-1"})
    with pytest.raises(MarkingError):
        mark_kanji(kanji(3), {"\u4e00": "N5"})
    with pytest.raises(MarkingError):
        mark_grammar(rules(["N5"]), {"missing": "A1-1"})


def test_unknown_jlpt_and_malformed_entries_are_refused() -> None:
    with pytest.raises(MarkingError):
        mark_kanji([{"kanji": "亻", "jlpt": "N0", "used_in": 1}])
    with pytest.raises(MarkingError):
        mark_kanji([{"kanji": "二字", "jlpt": "N5", "used_in": 1}])
    with pytest.raises(MarkingError):
        mark_grammar([{"rule_id": "r", "level": None}])


def test_boundary_report_names_tiers_and_says_grammar_is_file_order() -> None:
    report = boundary_report(
        kanji(4),
        rules(["N5", "N5", "N5", "N5"]),
        mark_kanji(kanji(4)),
        mark_grammar(rules(["N5"] * 4)),
    )
    text = "\n".join(report)
    assert "A1: kanji 4, rules 4" in text
    assert "A1-1: 2 kanji, used_in 4..3" in text
    assert "A1-1: 2 rules (file order), «правило 0» … «правило 1»" in text
    assert "C2: kanji 0, rules 0" in text


def test_shipped_overrides_file_is_well_formed() -> None:
    repo_root = Path(__file__).resolve().parents[2]
    data = json.loads(
        (repo_root / "scripts/data/step_marking_overrides.json").read_text(
            encoding="utf-8"
        )
    )
    assert set(data) == {"kanji", "grammar"}
    for step in [*data["kanji"].values(), *data["grammar"].values()]:
        validate_step(step)
