"""Behavior pins for the #1780 selection rule (repo-only, ADR-083).

The earlier pins check the witness shape and the wording of the two Russian
fixes. They do not check that every listed ref is actually a false match: a
legitimate standalone occurrence with a plausible-looking `reason` would pass
them and be deleted from the corpus. These tests close that gap without
reading the mutable corpus — a pin on live production state would rot on the
next deploy.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT / "docs" / "worklogs" / "2026-11-30-translation-audit-tails-1780.json"
)
CJK = re.compile(r"[ぁ-ゖァ-ヶー一-龯]+")
SEGMENTED = re.compile(r"([ぁ-ゖァ-ヶー一-龯]+)\+([ぁ-ゖァ-ヶー一-龯]+)")
BOUNDARY_NEIGHBOR = re.compile(r"границу с «([^»]+)»")


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def _span_inside(ja: str, host: str, start: int, end: int) -> bool:
    pos = ja.find(host)
    while pos != -1:
        if pos <= start and end <= pos + len(host):
            return True
        pos = ja.find(host, pos + 1)
    return False


def _boundary_inside(ja: str, neighbor: str, start: int, end: int) -> bool:
    pos = ja.find(neighbor)
    while pos != -1:
        if start < pos < end:
            return True
        pos = ja.find(neighbor, pos + 1)
    return False


def test_every_removed_ref_is_a_parasitic_or_absent_match(
    witness: dict[str, object],
) -> None:
    # Arrange
    rows = witness["false_alignment_refs"]

    # Act
    unjustified: list[tuple[str, int]] = []
    for row in rows:
        start, end = row["ref"][1], row["ref"][2]
        ja, word, reason = row["ja"], row["word"], row["reason"]
        if start < 0:
            if word in ja:
                unjustified.append((word, row["sid"]))
            continue
        if ja[start:end] != word:
            unjustified.append((word, row["sid"]))
            continue
        hosts = [
            token
            for token in CJK.findall(reason)
            if word in token and len(token) > len(word)
        ]
        hosts.extend(
            "".join(parts)
            for parts in SEGMENTED.findall(reason)
            if word in "".join(parts) and len("".join(parts)) > len(word)
        )
        justified = any(_span_inside(ja, host, start, end) for host in hosts)
        neighbor = BOUNDARY_NEIGHBOR.search(reason)
        if not justified and neighbor:
            justified = _boundary_inside(ja, neighbor.group(1), start, end)
        if not justified:
            unjustified.append((word, row["sid"]))

    # Assert
    assert not unjustified, f"refs without a false-match host: {unjustified}"


def test_survival_sample_keeps_the_declared_legitimate_occurrences(
    witness: dict[str, object],
) -> None:
    # Arrange
    expected = {
        ("セミ", 15786),
        ("タイル", 12531),
        ("中立", 12345),
        ("中立", 22255),
        ("ノー", 17794),
        ("レディー", 21546),
    }
    removed = {(row["word"], row["sid"]) for row in witness["false_alignment_refs"]}

    # Act
    sample = witness["rule_check"]["survival_sample"]
    present = {(item["word"], item["sid"]) for item in sample}

    # Assert
    assert present == expected
    assert not (present & removed)
    assert all(item["word"] in item["ja"] for item in sample)


def test_index_rule_input_hash_differs_from_serialized_index_hash(
    witness: dict[str, object],
) -> None:
    # Arrange
    binding = witness["patch_set"]["index_h"]
    file_hashes = witness["patch_set"]["files"]["examples/index.json"].values()

    # Act / Assert
    # The rule hashes canonical JSON, not the serialized object; the two
    # digests describe different inputs and must not be confused.
    assert binding["input_sha256"] not in file_hashes


def test_gloss_additions_cover_both_compound_senses(
    witness: dict[str, object],
) -> None:
    # Arrange
    fix = witness["gloss_fix"]
    added = [sense.lower() for sense in fix["added"]]

    # Act / Assert
    assert any("удар" in sense or "бить" in sense for sense in added)
    assert any("опер" in sense or "опир" in sense for sense in added)
    assert len(added) == 2


def test_compound_fixes_replace_the_declared_broken_translations(
    witness: dict[str, object],
) -> None:
    # Arrange
    declared = {
        18825: 'Птичий глаз, который вы видите, на самом деле является семенем дерева, известного как "мукурожи".',
        14401: "Не толкайте стол локтем.",
    }

    # Act
    actual = {fix["sid"]: fix["before"] for fix in witness["compound_verb_fixes"]}

    # Assert
    assert actual == declared
