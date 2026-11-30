"""Behavior pins for the #1780 selection rule (repo-only, ADR-083).

The earlier pins check the witness shape and the wording of the two Russian
fixes. They do not check that every listed ref is actually a false match: a
legitimate standalone occurrence with a plausible-looking `reason` would pass
them and be deleted from the corpus. These tests close that gap without
reading the mutable corpus — a pin on live production state would rot on the
next deploy (the К2/К3 bad-test class).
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


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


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
            if word in token and len(token) > len(word) and token in ja
        ]
        hosts.extend(
            "".join(parts)
            for parts in SEGMENTED.findall(reason)
            if word in "".join(parts)
            and len("".join(parts)) > len(word)
            and "".join(parts) in ja
        )
        crosses_token_boundary = "пересекает границу" in reason
        if not hosts and not crosses_token_boundary:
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


def test_index_hash_rule_hashes_the_generator_input_not_a_file(
    witness: dict[str, object],
) -> None:
    # Arrange
    binding = witness["patch_set"]["index_h"]
    file_hashes = witness["patch_set"]["files"]["examples/index.json"]

    # Act / Assert
    assert 'h=""' in binding["rule"]
    assert binding["before"] == binding["input_sha256"]
    assert binding["after"] != binding["before"]
    # The rule covers canonical JSON, not the serialized object, so its
    # digests must not be confused with the file digests of the same object.
    assert binding["before"] not in file_hashes.values()
    assert binding["after"] not in file_hashes.values()


def test_removed_refs_are_unique_triples(
    witness: dict[str, object],
) -> None:
    # Arrange
    rows = witness["false_alignment_refs"]

    # Act
    triples = [(row["word"], row["sid"], tuple(row["ref"])) for row in rows]

    # Assert
    assert len(triples) == len(set(triples))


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
