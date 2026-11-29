"""Deploy-facing binding invariants of the #1775 audit-tail witness.

The witness lists changed fields and, separately, the corpus objects to deploy.
A correct multiset spread over the wrong shards would still pass a whole-file
comparison, but the deploy would write right edits into wrong objects. These
pins bind every record to the object its own path names.

As in the sibling witness tests, only the repository is read: the corpus lives
outside it (ADR-083), so a pin on mutable production state cannot rot.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT / "docs" / "worklogs" / "2026-11-29-translation-audit-tail-1775.json"
)


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_patch_entries_bind_records_to_their_own_shard(
    witness: dict[str, object],
) -> None:
    files = witness["patch_set"]["files"]
    paths = [entry["path"] for entry in files]
    assert len(paths) == len(set(paths)), paths

    for entry in files:
        path = entry["path"]
        assert sorted(entry["sids"]) == sorted(
            fix["sid"] for fix in witness["example_fixes"] if fix["path"] == path
        ), entry
        assert sorted(entry["words"]) == sorted(
            [
                fix["word"]
                for fix in witness["gloss_duplicate_fixes"]
                if fix["path"] == path
            ]
            + [fix["word"] for fix in witness["gloss_additions"] if fix["path"] == path]
        ), entry
        assert sorted(entry["removed_senses"]) == sorted(
            fix["removed"]
            for fix in witness["gloss_duplicate_fixes"]
            if fix["path"] == path
        ), entry
        assert sorted(entry["added_senses"]) == sorted(
            fix["added"] for fix in witness["gloss_additions"] if fix["path"] == path
        ), entry


def test_gloss_additions_support_the_sid_they_cite(
    witness: dict[str, object],
) -> None:
    examples = {fix["sid"]: fix for fix in witness["example_fixes"]}
    for addition in witness["gloss_additions"]:
        sid = addition["sid"]
        assert sid in examples, addition
        assert examples[sid]["word"] == addition["word"], addition
