"""Deploy-facing binding invariants of the #1780 patch-set.

A correct multiset spread over the wrong corpus objects would still pass a
whole-file comparison but deploy right edits into wrong shards. These pins bind
every witness record to the object named by its own path; they read only the
repository (ADR-083) and never touch the live corpus.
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
INDEX = "examples/index.json"


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_patch_files_cover_exactly_the_declared_objects(
    witness: dict[str, object],
) -> None:
    patch = witness["patch_set"]
    files = patch["files"]
    assert set(files) == {
        INDEX,
        "examples/data/s0014.json",
        "examples/data/s0018.json",
        "dictionary/chunk_07.json",
        "dictionary/vocabulary.rkyv",
    }
    for hashes in files.values():
        assert re.fullmatch(r"[0-9a-f]{64}", hashes["before"])
        assert re.fullmatch(r"[0-9a-f]{64}", hashes["after"])
        assert hashes["before"] != hashes["after"]


def test_index_hash_rule_is_reproducible(witness: dict[str, object]) -> None:
    index_h = witness["patch_set"]["index_h"]
    assert index_h["input_sha256"] == index_h["before"]
    assert index_h["after"] != index_h["before"]
    assert "canonical JSON" in index_h["rule"]


def test_every_removed_ref_is_bound_to_the_index_object(
    witness: dict[str, object],
) -> None:
    binding = witness["patch_set"]["bindings"][INDEX]
    rows = witness["false_alignment_refs"]
    assert binding["removed_ref_count"] == len(rows)
    assert sorted(binding["words"]) == sorted({row["word"] for row in rows})
    assert binding["sids"] == sorted({row["sid"] for row in rows})


def test_shard_fixes_bind_to_their_own_sid(witness: dict[str, object]) -> None:
    patch = witness["patch_set"]
    fixes = witness["compound_verb_fixes"]
    for fix in fixes:
        path = fix["path"]
        assert path in patch["bindings"]
        assert patch["bindings"][path]["sids"] == [fix["sid"]]
        assert patch["bindings"][path]["words"] == ["突く"]
        assert fix["path"] in patch["files"]
    assert "突く" in patch["bindings"]["dictionary/chunk_07.json"]["words"]
    assert patch["bindings"]["dictionary/vocabulary.rkyv"]["field"] == "derived"


def test_overlap_map_names_both_pending_patch_sets(
    witness: dict[str, object],
) -> None:
    overlap = witness["patch_set"]["overlap"]
    for task in ("#1773", "#1775"):
        shared = overlap[task]["shared"]
        assert "examples/data/s0014.json" in shared
        assert "examples/data/s0018.json" in shared
    assert "dictionary/chunk_07.json" in overlap["#1775"]["shared"]
    assert "突く" in overlap["#1775"]["word_level"]


def test_patch_set_archive_is_attached(witness: dict[str, object]) -> None:
    archive = witness["patch_set"]["archive"]
    assert archive["key"].startswith("blobs/origa/1780/")
    assert "url" not in archive
    assert "X-Amz" not in json.dumps(witness)
    assert re.fullmatch(r"[0-9a-f]{64}", archive["sha256"])
    assert archive["bytes"] > 0
    assert "scripts" in archive["contents"]
    contract = witness["patch_set"]["apply_contract"]
    assert "до записи" in contract["before_check"]
    assert "files[*].after" in contract["archive_after_check"]
    assert "before/" in contract["backup"]
    assert "восстанавливается" in contract["failure"]
    assert "restore" in contract["restore"]
    assert "after-сверка" in contract["rkyv"]


def test_manifest_reference_is_a_scratch_snapshot(
    witness: dict[str, object],
) -> None:
    reference = witness["patch_set"]["manifest_reference"]
    assert reference["files"] == 832
    assert re.fullmatch(r"[0-9a-f]{64}", reference["sha256"])
    assert "scratch reference only" in reference["note"]
