"""Invariants of the #1780 audit-tail witness (repo-only, ADR-083).

The canonical corpus lives outside the repository, so pins guard the durable
artifact: the defect-based selection rule, both halves of the compound 突く
verdict and the gate that keeps the patch-set off production without an owner
command. They complement, and do not weaken, the #1773 witness pins.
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


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_reconciliation_records_the_defect_based_rule(
    witness: dict[str, object],
) -> None:
    rec = witness["source_reconciliation"]
    assert rec["title"] == 94
    assert rec["review_1773"] == 99
    assert rec["label_false_alignment"] == 76
    assert sum(rec["label_breakdown"].values()) == 76
    assert rec["template_rows_labeled_other"] == 13
    assert rec["content_based_rows"] == 91
    assert sum(rec["content_based_breakdown"].values()) == 91
    assert (rec["content_based_words"], rec["content_based_sids"]) == (91, 88)
    assert (rec["content_based_refs"], rec["with_ノット_refs"]) == (130, 133)
    assert "содержимому вердикта" in rec["rule"]
    assert "source_reason_sid_convention" in rec


def test_compound_fixes_use_ja_and_en_sense_evidence(
    witness: dict[str, object],
) -> None:
    fixes = witness["compound_verb_fixes"]
    assert {fix["sid"] for fix in fixes} == {18825, 14401}
    for fix in fixes:
        assert fix["word"] == "突く"
        assert fix["class"] == "A + другой дефект"
        assert fix["field"] == "ru"
        assert fix["path"] == f"examples/data/s{fix['sid'] // 1000:04d}.json"
        assert fix["before"] != fix["after"] and fix["after"].strip()
        assert fix["ja"].strip() and fix["en"].strip()
        text = fix["after"].lower()
        if fix["sid"] == 14401:
            assert "тык" not in text and "толк" not in text, fix
            assert any(word in text for word in ("не ", "перестань", "прекрати")), fix
            assert any(word in text for word in ("опер", "опир", "полож")), fix
            assert "локт" in text, fix
        else:
            assert any(word in text for word in ("бьют", "удар", "бить")), fix
            assert any(word in text for word in ("мяч", "шар")), fix
            assert any(word in text for word in ("мукур", "мыльн")), fix
        senses = {str(item["sense"]).strip() for item in fix["evidence"]}
        assert senses and "" not in senses, fix
        assert (
            any("опер" in sense for sense in senses)
            if fix["sid"] == 14401
            else any("удар" in sense for sense in senses)
        ), fix
        locales = {item["locale"] for item in fix["evidence"]}
        assert {"ja", "en"} <= locales
        sources = {"ja": fix["ja"], "en": fix["en"], "ko": fix["ko"]}
        for item in fix["evidence"]:
            assert item["locale"] in sources
            assert item["quote"].strip() in sources[item["locale"]], fix


def test_gloss_fix_closes_the_confirmed_A_half(witness: dict[str, object]) -> None:
    fix = witness["gloss_fix"]
    assert fix["word"] == "突く"
    assert fix["field"] == "ru.t"
    assert len(fix["added"]) == 2
    assert fix["after"] == fix["before"] + fix["added"]
    assert all(sense not in fix["before"] for sense in fix["added"])
    assert {item["quote"] for item in fix["evidence"]} <= set(fix["en_reference"])
    assert fix["derived_blob"] == "dictionary/vocabulary.rkyv"


def test_false_refs_carry_ja_aligned_evidence(witness: dict[str, object]) -> None:
    rows = witness["false_alignment_refs"]
    assert len(rows) == 99
    keys = [(row["word"], row["sid"]) for row in rows]
    assert len(keys) == len(set(keys))
    outside = [row for row in rows if row["basis"] != "вердикт аудита #1742/#1773"]
    assert len(outside) == 7
    announced = {
        ("信", 1370): 56,
        ("公", 11130): 17277,
        ("供", 18797): 221,
    }
    for (word, sid), verdict_sid in announced.items():
        row = next(item for item in rows if item["word"] == word and item["sid"] == sid)
        assert row["verdict_row_sid"] == verdict_sid
    assert any(row.get("source_reason_sid_differs") for row in rows)
    for row in rows:
        assert row["path"] == "examples/index.json"
        start, end = row["ref"][1], row["ref"][2]
        assert row["ref"][0] == row["sid"]
        assert row["ja"].strip() and row["reason"].strip()
        if start < 0:
            assert (start, end) == (-1, -1) and row["span"] == "-1/-1"
            assert row["word"] not in row["ja"], row
        else:
            assert row["span"] == row["word"] == row["ja"][start:end]


def test_rule_check_counts_match_the_removals(witness: dict[str, object]) -> None:
    check = witness["rule_check"]
    assert check["pool_refs_checked"] == 130
    assert (check["refs_outside_verdicts"], check["false_outside_verdicts"]) == (41, 7)
    assert check["removed_refs"] == len(witness["false_alignment_refs"])
    assert check["affected_words"] == 92
    assert check["words_left_without_refs"] == 71
    removed = {(row["word"], row["sid"]) for row in witness["false_alignment_refs"]}
    assert all(
        (item["word"], item["sid"]) not in removed for item in check["survival_sample"]
    )


def test_deploy_gate_and_class_carriers_are_explicit(
    witness: dict[str, object],
) -> None:
    deploy = witness["deploy"]
    assert deploy["status"] == "not_deployed"
    assert "только по отдельной команде" in deploy["gate"]
    assert any("rebase" in item for item in deploy["preconditions"])
    assert any("rkyv" in item for item in deploy["preconditions"])
    assert "симметрич" in deploy["rollback"]
    carriers = witness["carriers"]
    assert "1792" in carriers["root_cause"] and "1793" in carriers["class_remainder"]


def test_corpus_snapshot_uses_manifest_shape(witness: dict[str, object]) -> None:
    snapshot = witness["corpus_snapshot"]
    assert snapshot["path"] == "$ORIGA_CDN_DIR / ~/origa-cdn"
    assert snapshot["file_count"] == 832
    assert re.fullmatch(r"[0-9a-f]{64}", snapshot["manifest_sha256"])
    assert re.fullmatch(
        r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z", snapshot["manifest_generated_at"]
    )
