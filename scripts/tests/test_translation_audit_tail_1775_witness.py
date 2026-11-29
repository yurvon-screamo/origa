"""Guards for the #1775 audit-tail witness.

The witness records the re-translation of 11 class-B examples, 7 class-A
examples and the removal of four duplicate senses from RU glosses. The
canonical corpus lives outside the repository (ADR-083), so these tests read
only the repository: a pin on mutable production state cannot rot. They
complement, and do not weaken, the #1742 witness guards.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT
    / "docs"
    / "worklogs"
    / "2026-11-29-translation-audit-tail-1775.json"
)
LOCALES = {"ja", "en", "vi", "ko"}
CLASS_B_SIDS = {
    13858,
    11396,
    14412,
    4824,
    5284,
    7439,
    10379,
    11794,
    19199,
    13768,
    18032,
}
CLASS_A_SIDS = {16997, 18473, 13182, 13183, 10301, 1704, 18204}
GLOSS_WORDS = {"伝える", "習い", "ごろごろ", "被る"}


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_scope_counts_match_the_handed_down_queues(
    witness: dict[str, object],
) -> None:
    fixes = witness["example_fixes"]
    assert len(fixes) == 18
    assert witness["scope"] == {
        "class_B_sids": 11,
        "class_A_sids": 7,
        "gloss_duplicate_words": 4,
    }
    assert {f["sid"] for f in fixes if f["class"] == "B"} == CLASS_B_SIDS
    assert {f["sid"] for f in fixes if f["class"] == "A"} == CLASS_A_SIDS
    assert {f["word"] for f in witness["gloss_duplicate_fixes"]} == GLOSS_WORDS


def test_every_example_fix_changes_the_ru_field_with_evidence(
    witness: dict[str, object],
) -> None:
    for fix in witness["example_fixes"]:
        assert fix["field"] == "ru", fix
        assert isinstance(fix["before"], str) and fix["before"].strip(), fix
        assert isinstance(fix["after"], str) and fix["after"].strip(), fix
        assert fix["before"] != fix["after"], fix
        assert fix["reason"].strip(), fix
        assert fix["pending_queue_reason"].strip(), fix
        evidence = fix["evidence"]
        assert evidence["locale"] in LOCALES, fix
        assert evidence["quote"].strip(), fix


def test_example_fixes_address_the_right_shard_and_keep_sids_unique(
    witness: dict[str, object],
) -> None:
    sids = [f["sid"] for f in witness["example_fixes"]]
    assert len(sids) == len(set(sids)), sids
    for fix in witness["example_fixes"]:
        assert fix["path"] == f'examples/data/s{fix["sid"] // 1000:04d}.json', fix


def test_gloss_fixes_remove_exactly_one_duplicated_sense(
    witness: dict[str, object],
) -> None:
    for fix in witness["gloss_duplicate_fixes"]:
        assert fix["field"] == "ru.t", fix
        before, after, removed = fix["before"], fix["after"], fix["removed"]
        assert before != after, fix
        assert len(after) == len(before) - 1, fix
        assert removed in before and removed not in after, fix
        assert any(
            before == after[:index] + [removed] + after[index:]
            for index in range(len(after) + 1)
        ), fix
        assert fix["reason"].strip(), fix
        assert fix["evidence"]["locale"] in LOCALES, fix
        assert fix["evidence"]["quote"].strip(), fix


def test_patch_set_files_cover_every_changed_path(
    witness: dict[str, object],
) -> None:
    expected = {
        fix["path"] for fix in witness["example_fixes"]
    } | {fix["path"] for fix in witness["gloss_duplicate_fixes"]}
    files = witness["patch_set"]["files"]
    assert {f["path"] for f in files} == expected
    for entry in files:
        assert re.fullmatch(r"[0-9a-f]{64}", entry["sha256_before"]), entry
        assert re.fullmatch(r"[0-9a-f]{64}", entry["sha256_after"]), entry
        assert entry["bytes_before"] > 0 and entry["bytes_after"] > 0, entry
        assert entry["sha256_before"] != entry["sha256_after"], entry
    assert witness["patch_set"]["live_corpus_touched"] is False
    assert "rkyv" in witness["patch_set"]["rkyv_note"]


def test_deploy_stays_gated_behind_an_explicit_owner_command(
    witness: dict[str, object],
) -> None:
    deploy = witness["deploy"]
    assert deploy["status"] == "not_deployed"
    assert "NFT-2" in deploy["gate"] and "#1463" in deploy["gate"]
    assert "не экстраполируется" in deploy["authorization_note"]
    assert "Да, делай сам все что требуется" not in json.dumps(witness)


def test_corpus_snapshot_pins_the_production_manifest(
    witness: dict[str, object],
) -> None:
    snapshot = witness["corpus_snapshot"]
    assert snapshot["manifest_generated_at"] == "2026-11-28T21:50:09Z"
    assert re.fullmatch(r"[0-9a-f]{64}", snapshot["manifest_sha256"]), snapshot
    assert snapshot["file_count"] == 832
    assert witness["source_audit"]["pr"] == "origa#1007"


def test_source_register_is_the_1742_verdict_blob(
    witness: dict[str, object],
) -> None:
    assert witness["source_audit"]["task"] == "uwuwu#1742"
    assert witness["source_audit"]["register_key"] == (
        "blobs/origa/1742/"
        "c1e41b53-77ff-4763-b81f-7f7b56c84876-register-verdicts-final.json"
    )
