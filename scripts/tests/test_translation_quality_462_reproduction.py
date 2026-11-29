"""Guards for the 462-word translation-quality witness (uwuwu#1773).

The witness is applied later to the canonical CDN corpus (ADR-083). The
default suite pins the repository artifact: coverage, evidence, duplicate
decisions and the exact translations that review had to correct. One test
compares the witness against the machine-local corpus when that corpus is
seeded and its manifest still matches the witness snapshot; it skips on a
machine without the corpus and after the corpus manifest moves on. The real
application is performed by `build_patch.py` from the attached reproduction
archive, which is a manual step (no deploy without the owner's command).

The pins name translation defects that review found in the witness: a silent
return of one of them must fail the build.
"""

from __future__ import annotations

import hashlib
import json
import shutil
from collections import defaultdict
from pathlib import Path
from typing import Any

import pytest

from _cdn_corpus import corpus_dir

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT / "docs" / "worklogs" / "2026-11-29-translation-quality-462.json"
)


@pytest.fixture(scope="module")
def witness() -> dict[str, Any]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def canonical_bytes(entries: list[dict[str, Any]]) -> bytes:
    """The corpus layout: compact JSON, no spaces, original key order."""
    return json.dumps(entries, ensure_ascii=False, separators=(",", ":")).encode(
        "utf-8"
    )


def shard_relative_path(sid: int) -> str:
    return f"examples/data/s{sid // 1000:04d}.json"


def apply_changes(
    witness: dict[str, Any], root: Path, changes: list[dict[str, Any]] | None = None
) -> None:
    """Apply the witness changes, checking each recorded ``before``."""
    for change in changes if changes is not None else witness["changes"]:
        sid = change["sid"]
        path = root / shard_relative_path(sid)
        entries: list[dict[str, Any]] = json.loads(path.read_bytes())
        matched = [entry for entry in entries if entry["i"] == sid]
        assert len(matched) == 1, f"sid {sid}: expected one example in {path}"
        entry = matched[0]
        if entry["ru"] != change["before"]:
            raise AssertionError(f"stale before sid {sid}: {entry['ru']!r}")
        entry["ru"] = change["after"]
        path.write_bytes(canonical_bytes(entries))


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def test_corpus_snapshot_date_is_the_frozen_fact(witness: dict[str, Any]) -> None:
    # This date is the skip key of the live test. If it drifts, that test
    # silently disables itself instead of checking the corpus.
    assert witness["corpus_snapshot"]["manifest_generated_at"] == "2026-11-28T21:50:09Z"


def test_no_op_rows_outside_changes_are_recorded(witness: dict[str, Any]) -> None:
    changed = {change["sid"] for change in witness["changes"]}
    assert {row["sid"] for row in witness["no_change"]} - changed
    assert len(witness["no_change"]) == witness["audit"]["no_change_rows"]


def test_duplicate_decisions_are_the_texts_actually_applied(
    witness: dict[str, Any],
) -> None:
    after_by_sid = {change["sid"]: change["after"] for change in witness["changes"]}
    applied = 0
    for decision in witness["duplicate_decisions"]:
        if decision["sid"] in after_by_sid:
            assert after_by_sid[decision["sid"]] == decision["chosen"], decision
            assert decision["chosen"] != decision["rejected"], decision
            applied += 1
        else:
            # #1742 already deployed the chosen text; no local change is due.
            assert any(
                row["sid"] == decision["sid"] and "уже исправлено" in row["reason"]
                for row in witness["no_change"]
            ), decision
    assert applied == 11


@pytest.mark.parametrize(
    ("sid", "required", "forbidden"),
    [
        (21834, ["у неё", "привязанность"], ["у меня к ней"]),
        (13090, ["крокодилов", "самцы"], ["кролики", "размножаются только самцы"]),
        (19296, ["созданный Синдзо Абе"], ["синтоши"]),
        (17061, ["разменять", "десятидолларовую"], ["разорвать"]),
        (5776, ["мышечная боль", "всём теле"], []),
        (3861, ["масштаба"], []),
        (19030, ["пропитан", "запахом лака"], ["от красок"]),
        (272, ["вторникам", "средам"], ["по понедельникам и средам"]),
        (8047, ["Анкоридж"], ["Анклаж"]),
        (6752, ["Пепперберг"], ["Пеппербаг"]),
        (5299, ["Во-четвёртых"], ["На четвертом месте"]),
        (13184, ["плаще"], ["рукаве куртки"]),
        (10513, ["глушитель"], ["шарф"]),
        (4968, ["прилив", "отлив"], []),
        (10232, ["международная организация"], ["одно из", "одна из"]),
        (20198, ["«нет»"], ["безразмерного"]),
    ],
)
def test_reviewed_translation_stays_fixed(
    witness: dict[str, Any], sid: int, required: list[str], forbidden: list[str]
) -> None:
    change = next(item for item in witness["changes"] if item["sid"] == sid)
    after = change["after"].casefold()
    for fragment in required:
        assert fragment.casefold() in after, (sid, fragment, change["after"])
    for fragment in forbidden:
        assert fragment.casefold() not in after, (sid, fragment, change["after"])


def test_live_corpus_reproduction(witness: dict[str, Any], tmp_path: Path) -> None:
    """Patch a copy of the canonical corpus while its snapshot is current."""
    corpus = corpus_dir()
    manifest_path = corpus / "manifest.json"
    if not manifest_path.is_file():
        pytest.skip("local canonical corpus is absent")
    manifest: dict[str, Any] = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest["generated_at"] != witness["corpus_snapshot"]["manifest_generated_at"]:
        pytest.skip("corpus manifest moved past the witness snapshot")
    assert manifest["files"] == witness["corpus_snapshot"]["files"]

    shard_hashes = witness["reproduction"]["shard_hashes"]
    changes_by_shard: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for change in witness["changes"]:
        changes_by_shard[shard_relative_path(change["sid"])].append(change)
    assert set(shard_hashes) == set(changes_by_shard)

    pending: list[dict[str, Any]] = []
    for relative, recorded in shard_hashes.items():
        source = corpus / relative
        if not source.is_file():
            pytest.skip(f"local corpus shard is absent: {relative}")
        current = sha256(source)
        target = tmp_path / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        if current == recorded["before"]:
            pending.extend(changes_by_shard[relative])
        elif current == recorded["after"]:
            # The window after shards are patched but before the manifest is
            # rebuilt: verify the applied text instead of re-applying it.
            entries: list[dict[str, Any]] = json.loads(source.read_bytes())
            for change in changes_by_shard[relative]:
                actual = next(
                    entry["ru"] for entry in entries if entry["i"] == change["sid"]
                )
                assert actual == change["after"], (relative, change["sid"], actual)
        else:
            pytest.fail(f"{relative}: corpus bytes match neither before nor after")

    apply_changes(witness, tmp_path, pending)
    pending_sids = {change["sid"] for change in pending}
    for relative, recorded in shard_hashes.items():
        assert sha256(tmp_path / relative) == recorded["after"], relative
        source_entries: list[dict[str, Any]] = json.loads(
            (corpus / relative).read_bytes()
        )
        patched_entries: list[dict[str, Any]] = json.loads(
            (tmp_path / relative).read_bytes()
        )
        assert len(source_entries) == len(patched_entries)
        for old, new in zip(source_entries, patched_entries):
            differing = [key for key in old if old[key] != new[key]]
            expected = ["ru"] if new["i"] in pending_sids else []
            assert differing == expected, (relative, new["i"], differing)
