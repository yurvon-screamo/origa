"""Reproduction guards for the 462-word translation-quality witness (uwuwu#1773).

The witness is applied later to the canonical CDN corpus (ADR-083), so the
default suite never reads that mutable machine state: a pin on a live artifact
would rot on the next deploy (the К2/К3 bad-test class). These tests build a
byte-canonical fixture from the witness itself and exercise the whole patch
contract on the filesystem — sid → shard mapping, ``before`` guard, ``ru``-only
mutation, no-op rows left alone, and a refused second run. The live corpus is
checked only in an opt-in e2e run, while its manifest still matches the
witness snapshot.

Regression pins below name the translation defects that round-1 review found
in the witness: a fix that silently reverts one of them must fail the build.
"""

from __future__ import annotations

import hashlib
import json
import os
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
EXAMPLE_FIELDS = ("i", "x", "en", "f", "ru", "vi", "ko")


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


def build_fixture(witness: dict[str, Any], root: Path) -> dict[int, str]:
    """Write a mini corpus: every covered sid gets one canonical example."""
    rows = [*witness["changes"], *witness["no_change"]]
    before: dict[int, str] = {
        change["sid"]: change["before"] for change in witness["changes"]
    }
    fixture_ru: dict[int, str] = {}
    by_shard: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for row in rows:
        sid = row["sid"]
        if "path" in row:
            assert shard_relative_path(sid) == row["path"], row
        entries = by_shard[shard_relative_path(sid)]
        if any(entry["i"] == sid for entry in entries):
            continue
        translation = before.get(sid, f"unchanged-{sid}")
        fixture_ru[sid] = translation
        entries.append(
            {
                "i": sid,
                "x": f"word-{sid}",
                "en": f"english-{sid}",
                "f": f"furigana-{sid}",
                "ru": translation,
                "vi": f"vietnamese-{sid}",
                "ko": f"korean-{sid}",
            }
        )
    for relative, entries in by_shard.items():
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(canonical_bytes(entries))
    return fixture_ru


def apply_changes(witness: dict[str, Any], root: Path) -> None:
    """The deploy step: verify each ``before``, then rewrite only ``ru``."""
    for change in witness["changes"]:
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


def test_patch_applies_to_every_change_and_only_touches_ru(
    witness: dict[str, Any], tmp_path: Path
) -> None:
    before = build_fixture(witness, tmp_path)
    covered_sids = set(before)
    original = {
        path: path.read_bytes() for path in tmp_path.glob("examples/data/*.json")
    }

    apply_changes(witness, tmp_path)

    changed_sids = {change["sid"] for change in witness["changes"]}
    assert len(changed_sids) == witness["change_count"] == 354
    for path, raw in original.items():
        patched: list[dict[str, Any]] = json.loads(path.read_bytes())
        assert path.read_bytes() == canonical_bytes(patched)
        assert path.read_bytes() != raw, path
        original_entries: list[dict[str, Any]] = json.loads(raw)
        assert [entry["i"] for entry in patched] == [
            entry["i"] for entry in original_entries
        ]
        for old, new in zip(original_entries, patched):
            assert list(old) == list(new) == list(EXAMPLE_FIELDS)
            differing = [key for key in old if old[key] != new[key]]
            expected = ["ru"] if new["i"] in changed_sids else []
            assert differing == expected, (new["i"], differing)
    for change in witness["changes"]:
        sid = change["sid"]
        entries: list[dict[str, Any]] = json.loads(
            (tmp_path / shard_relative_path(sid)).read_bytes()
        )
        assert (
            next(entry["ru"] for entry in entries if entry["i"] == sid)
            == change["after"]
        )
    assert covered_sids - changed_sids, "fixture must keep no-op rows too"


def test_second_application_is_refused_before_writing(
    witness: dict[str, Any], tmp_path: Path
) -> None:
    build_fixture(witness, tmp_path)
    apply_changes(witness, tmp_path)
    patched = {
        path: path.read_bytes() for path in tmp_path.glob("examples/data/*.json")
    }

    with pytest.raises(AssertionError, match="stale before sid"):
        apply_changes(witness, tmp_path)

    assert {
        path: path.read_bytes() for path in tmp_path.glob("examples/data/*.json")
    } == patched


def test_no_op_rows_are_never_patched(witness: dict[str, Any], tmp_path: Path) -> None:
    build_fixture(witness, tmp_path)
    changed_sids = {change["sid"] for change in witness["changes"]}

    apply_changes(witness, tmp_path)

    untouched = [row for row in witness["no_change"] if row["sid"] not in changed_sids]
    assert untouched, "no-op rows must be present in the fixture"
    for row in untouched:
        entries: list[dict[str, Any]] = json.loads(
            (tmp_path / shard_relative_path(row["sid"])).read_bytes()
        )
        assert (
            next(entry["ru"] for entry in entries if entry["i"] == row["sid"])
            == f"unchanged-{row['sid']}"
        )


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
    assert applied >= 11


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


@pytest.mark.skipif(
    os.environ.get("UWUWU_E2E") != "1",
    reason="live corpus check is opt-in (UWUWU_E2E=1)",
)
def test_live_corpus_reproduction_while_snapshot_is_current(
    witness: dict[str, Any], tmp_path: Path
) -> None:
    """Manual run, automated: patch a copy of the canonical corpus."""
    corpus = corpus_dir()
    manifest_path = corpus / "manifest.json"
    if not manifest_path.is_file():
        pytest.skip("local canonical corpus is absent")
    manifest: dict[str, Any] = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest["generated_at"] != witness["corpus_snapshot"]["manifest_generated_at"]:
        pytest.skip("corpus manifest moved past the witness snapshot")

    for relative in witness["reproduction"]["shard_hashes"]:
        target = tmp_path / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(corpus / relative, target)
        expected = witness["reproduction"]["shard_hashes"][relative]["before"]
        assert sha256(corpus / relative) == expected, relative

    apply_changes(witness, tmp_path)
    changed_sids = {change["sid"] for change in witness["changes"]}

    for relative, recorded in witness["reproduction"]["shard_hashes"].items():
        assert sha256(tmp_path / relative) == recorded["after"], relative
        source: list[dict[str, Any]] = json.loads((corpus / relative).read_bytes())
        patched: list[dict[str, Any]] = json.loads((tmp_path / relative).read_bytes())
        for old, new in zip(source, patched):
            differing = [key for key in old if old[key] != new[key]]
            expected = ["ru"] if new["i"] in changed_sids else []
            assert differing == expected, (relative, new["i"], differing)
