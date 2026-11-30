"""Guards for the 462-word translation-quality witness (uwuwu#1773).

The witness is the reviewable artifact: it records each example translation
change, each reviewed no-op and the byte hashes of the affected corpus shards.
Pure tests read the repository only, so a pin on mutable CDN state cannot rot.
"""

from __future__ import annotations

import json
import re
from collections import Counter
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT / "docs" / "worklogs" / "2026-11-29-translation-quality-462.json"
)


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_witness_covers_all_462_defects(witness: dict[str, object]) -> None:
    changes = witness["changes"]
    no_change = witness["no_change"]
    audit = witness["audit"]
    assert witness["change_count"] == len(changes)
    assert audit["other_defect_words"] == 462
    assert {item["idx"] for item in [*changes, *no_change]} == set(range(462))
    assert sum(audit["outcomes"].values()) == audit["population"] == 9468
    assert audit["outcomes"]["другой дефект"] == 462


def test_every_change_really_changes_a_value(witness: dict[str, object]) -> None:
    for change in witness["changes"]:
        assert change["before"] != change["after"], change
        assert isinstance(change["after"], str) and change["after"].strip(), change
        assert change["field"] == "ru", change
        assert change["class"] == "другой дефект", change


def test_change_keys_are_unique(witness: dict[str, object]) -> None:
    keys = [(c["path"], c["field"], c["sid"]) for c in witness["changes"]]
    assert len(keys) == len(set(keys))
    sids = [item["sid"] for item in witness["changes"]]
    assert len(sids) == len(set(sids))


def test_shard_path_matches_the_example_sid(witness: dict[str, object]) -> None:
    for change in witness["changes"]:
        assert change["path"] == f"examples/data/s{change['sid'] // 1000:04d}.json"


def test_every_change_carries_a_ja_evidence_quote(witness: dict[str, object]) -> None:
    for change in witness["changes"]:
        evidence = change["evidence"]
        assert evidence["locale"] == "ja", change
        assert evidence["quote"].strip() in change["ja"], change
        assert change["source_reason"].strip(), change
        assert change["reason"].strip(), change


def test_no_op_rows_have_a_reason_and_no_after(witness: dict[str, object]) -> None:
    for item in witness["no_change"]:
        assert "after" not in item, item
        assert item["reason"].strip(), item
        assert item["source_reason"].strip(), item


def test_reproduction_hashes_cover_changed_shards(witness: dict[str, object]) -> None:
    hashes = witness["reproduction"]["shard_hashes"]
    expected = {c["path"] for c in witness["changes"]}
    assert set(hashes) == expected
    for value in hashes.values():
        assert re.fullmatch(r"[0-9a-f]{64}", value["before"]), value
        assert re.fullmatch(r"[0-9a-f]{64}", value["after"]), value
        assert value["before"] != value["after"], value


def test_reproduction_archive_is_attached(witness: dict[str, object]) -> None:
    archive = witness["reproduction"]["archive"]
    assert archive["key"].startswith("blobs/origa/1773/")
    assert archive["url"].startswith("https://")
    assert archive["contents"].strip()


def test_witness_records_that_deploy_was_not_authorized(
    witness: dict[str, object],
) -> None:
    assert "не деплоилось" in witness["deploy_status"]
    assert "deploy" not in witness


def test_defect_groups_are_recorded(witness: dict[str, object]) -> None:
    groups = Counter(c["defect_group"] for c in witness["changes"])
    assert dict(groups) == dict(witness["audit"]["defect_groups"])
    assert all(name for name in groups)


def test_corpus_snapshot_uses_the_manifest_shape(witness: dict[str, object]) -> None:
    snapshot = witness["corpus_snapshot"]
    assert snapshot["path"] == "$ORIGA_CDN_DIR / ~/origa-cdn"
    assert snapshot["file_count"] == 832
    assert len(snapshot["files"]) == 832
    assert all(re.fullmatch(r"[0-9a-f]{64}", h) for h in snapshot["files"].values())
    assert re.fullmatch(
        r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z", snapshot["manifest_generated_at"]
    )


def test_no_op_reasons_name_the_actual_decision(witness: dict[str, object]) -> None:
    template = "перевод верный, дефект не в тексте"
    assert all(item["reason"] != template for item in witness["no_change"])
    assert any(
        "дублирует правку sid" in item["reason"] for item in witness["no_change"]
    )
    assert any("уже исправлено" in item["reason"] for item in witness["no_change"])


def test_review_protocol_and_duplicate_decisions_are_recorded(
    witness: dict[str, object],
) -> None:
    verdicts = witness["review"]["verdicts"]
    assert len(verdicts) == 140
    assert {item["verdict"] for item in verdicts} == {"ok"}
    assert len({(item["idx"], item["sid"]) for item in verdicts}) == 140
    decisions = witness["duplicate_decisions"]
    assert len(decisions) == 12
    assert all(
        item["chosen"] != item["rejected"] and item["rationale"].strip()
        for item in decisions
    )
