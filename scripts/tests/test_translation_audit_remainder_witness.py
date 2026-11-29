"""Guards for the remainder translation-audit witness (uwuwu#1742).

The witness is the reviewable artifact of this audit: corrections, the
reviewer's protocol and all three surgical CDN deploys are recorded here. The
canonical corpus lives outside the repository (ADR-083); these pure tests read
the repository only, so a pin on mutable production state cannot rot.
"""

from __future__ import annotations

import json
from collections import Counter
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parents[2]
WITNESS_PATH = (
    REPO_ROOT / "docs" / "worklogs" / "2026-11-28-translation-audit-remainder.json"
)
LOCALES = {"ja", "en", "vi", "ko"}
RU_EVIDENCE = {("パンク", 13858), ("許容", 15842)}


@pytest.fixture(scope="module")
def witness() -> dict[str, object]:
    value: object = json.loads(WITNESS_PATH.read_text(encoding="utf-8"))
    assert isinstance(value, dict)
    return value


def test_witness_counts_cover_the_declared_population(
    witness: dict[str, object],
) -> None:
    changes = witness["changes"]
    audit = witness["audit"]

    assert witness["change_count"] == len(changes) == 513
    assert sum(audit["outcomes"].values()) == audit["population"] == 9468
    assert audit["covered_words"] == 7701
    assert (
        audit["unverified_pool"]
        == audit["covered_words"] + audit["unverified_remaining"]
    )
    assert dict(Counter(c["class"] for c in changes)) == {"A": 241, "B": 272}


def test_every_recorded_change_really_changes_a_value(
    witness: dict[str, object],
) -> None:
    for change in witness["changes"]:
        before = change["before"]
        assert before and (not isinstance(before, str) or before.strip()), change
        assert before != change["after"], change
        after = change["after"]
        assert after, change
        if isinstance(after, list):
            assert all(isinstance(sense, str) and sense for sense in after), change
        else:
            assert isinstance(after, str) and after.strip(), change


def test_change_keys_are_unique(witness: dict[str, object]) -> None:
    keys = [
        (c["path"], c["field"], tuple(c["sid"]), c["word"]) for c in witness["changes"]
    ]
    assert len(keys) == len(set(keys))


def test_every_change_has_a_reason(witness: dict[str, object]) -> None:
    for change in witness["changes"]:
        assert change["reason"].strip(), change


def test_gloss_changes_only_append_senses(witness: dict[str, object]) -> None:
    glosses = [c for c in witness["changes"] if c["class"] == "A"]
    assert glosses
    for change in glosses:
        assert change["field"] == "ru.t", change
        assert change["path"].startswith("dictionary/"), change
        assert change["after"][: len(change["before"])] == change["before"], change
        assert len(change["after"]) > len(change["before"]), change


def test_example_changes_address_the_right_shard_and_field(
    witness: dict[str, object],
) -> None:
    examples = [c for c in witness["changes"] if c["class"] == "B"]
    assert examples
    for change in examples:
        assert change["field"] == "ru", change
        assert change["word"] != "" and change["sid"], change
        assert all(
            change["path"] == f"examples/data/s{sid // 1000:04d}.json"
            for sid in change["sid"]
        ), change


def test_every_change_carries_structured_evidence(witness: dict[str, object]) -> None:
    for change in witness["changes"]:
        evidence = change["evidence"]
        assert evidence["locale"] in LOCALES, change
        assert evidence["quote"].strip(), change


def test_deploy_records_carry_authorization_and_edge_verification(
    witness: dict[str, object],
) -> None:
    for deploy in (
        witness["deploy"],
        witness["correction_deploy"],
        witness["final_deploy"],
    ):
        assert "Да, делай сам все что требуется" in deploy["authorized_by"]
        assert deploy["objects_uploaded"] == deploy["edge_verified"]
        assert deploy["ttl_hold_seconds"] >= 300
        assert deploy["final_files"] == witness["corpus_snapshot"]["file_count"]
        assert deploy["local_hash_mismatches"] == 0
    assert witness["correction_deploy"]["reverted_changes"] == 124
    assert set(witness["review"]["protocol"]) == {"A", "B", "не подтвердилось"}
    assert witness["final_deploy"]["restored_correct_B"] == 41
    assert witness["final_deploy"]["stale_hashes_corrected"] == 7
    assert "до корректирующего деплоя" in witness["final_deploy"]["manifest_base"]
    assert witness["source_register_key"] == witness["review"]["full_verdicts_key"]


def test_caveats_and_pending_queue_have_external_carriers(
    witness: dict[str, object],
) -> None:
    assert len(witness["caveat_restoration"]) == 11
    for fix in witness["caveat_restoration"]:
        assert fix["before"] != fix["after"], fix
    assert witness["pending_queue_task"] == "origa#1775"
    sids = [sid for item in witness["pending_queue"] for sid in item["sid"]]
    assert sids and len(sids) == len(set(sids)), sids
    for item in witness["pending_queue"]:
        assert item["word"] and item["sid"] and item["reason"].strip(), item


def test_reverts_are_disjoint_from_changes_and_carry_evidence(
    witness: dict[str, object],
) -> None:
    """The 83 reviewer-rejected fixes are a distinct section, not double-counted."""
    reverts = witness["reverts"]
    assert len(reverts) == 83
    change_keys = {
        (c["path"], tuple(c["sid"]), c["word"], c["field"]) for c in witness["changes"]
    }
    keys = []
    for c in reverts:
        keys.append((c["path"], tuple(c["sid"]), c["word"], c["field"]))
        assert c["sid"], c
        assert c["before"] != c["after"], c
        assert c["reason"].strip(), c
        assert c["class"] in {"A", "B"}, c
        evidence = c["evidence"]
        # Two reverted B fixes legitimately cite ru: they are the history of a
        # rejected edit, not a confirmation under the A/B contract.
        assert evidence["locale"] in LOCALES or (
            evidence["locale"] == "ru"
            and c["class"] == "B"
            and {(c["word"], sid) for sid in c["sid"]} <= RU_EVIDENCE
        ), c
        assert evidence["quote"].strip(), c
        if c["class"] == "A":
            assert isinstance(c["before"], list) and c["before"], c
            assert all(
                isinstance(s, str) and s.strip() for s in c["before"] + c["after"]
            ), c
            assert c["field"] == "ru.t" and c["path"].startswith("dictionary/"), c
            assert c["after"][: len(c["before"])] == c["before"], c
        else:
            assert all(
                isinstance(c[k], str) and c[k].strip() for k in ("before", "after")
            ), c
            assert c["field"] == "ru" and c["path"].startswith("examples/"), c
            assert all(
                c["path"] == f"examples/data/s{sid // 1000:04d}.json"
                for sid in c["sid"]
            ), c
    assert len(keys) == len(set(keys))
    assert not (set(keys) & change_keys)


def test_postprocessing_passes_are_folded_into_final_changes(
    witness: dict[str, object],
) -> None:
    """Text cleanups and restored caveats are recorded twice on purpose:

    as their own pass and as the final value inside ``changes``.  The value
    shipped to production is the one in ``changes``; this pin keeps the two
    representations from drifting apart (both were checked live at Testing).
    """
    changes = {(c["path"], tuple(c["sid"]), c["word"]): c for c in witness["changes"]}
    for section, expected in (("text_cleanups", 43), ("caveat_restoration", 11)):
        records = witness[section]
        assert len(records) == expected, section
        seen = set()
        for c in records:
            key = (c["path"], tuple(c["sid"]), c["word"])
            assert key not in seen, (section, c)
            seen.add(key)
            assert c["before"] != c["after"], c
            assert c["reason"].strip(), c
            assert c["path"].startswith("dictionary/"), c
            assert key in changes, (section, c)
            assert changes[key]["after"] == c["after"], (section, c)
            assert (
                c["before"][: len(changes[key]["before"])] == changes[key]["before"]
            ), (
                section,
                c,
            )
            assert len(c["before"]) > len(changes[key]["before"]), (section, c)
            assert all(isinstance(s, str) and s.strip() for s in c["after"]), c


def _gloss_core(gloss: str) -> str:
    return gloss.partition("(")[0].strip().rstrip(",").lower()


# Two normalisations correct the spelling of the added sense itself.
SPELLING_FIXES = {"水田": {"мидзута"}, "粋": {"суть, квинтэссенция"}}


def test_text_cleanups_never_add_gloss_senses(
    witness: dict[str, object],
) -> None:
    cleanups = witness["text_cleanups"]
    assert cleanups
    for c in cleanups:
        assert c["field"] == "ru.t", c
        assert len(c["after"]) <= len(c["before"]), c
        have = Counter(_gloss_core(b) for b in c["before"]) + Counter(
            SPELLING_FIXES.get(c["word"], ())
        )
        added = Counter(_gloss_core(a) for a in c["after"]) - have
        assert not added, (c, added)


def _blank_paths(value: object, path: str = "") -> list[str]:
    """JSON paths of every whitespace-only string below ``value``."""
    if isinstance(value, str):
        return [] if value.strip() else [path or "<root>"]
    if isinstance(value, dict):
        return [
            p
            for key, item in value.items()
            for p in _blank_paths(item, f"{path}.{key}")
        ]
    if isinstance(value, list):
        return [
            p
            for i, item in enumerate(value)
            for p in _blank_paths(item, f"{path}[{i}]")
        ]
    return []


def test_witness_carries_no_blank_strings(witness: dict[str, object]) -> None:
    """A sense, a quote, a reason or a word made of whitespace only is a broken
    record, whatever section it sits in."""
    blanks = _blank_paths(witness)
    assert not blanks, blanks[:10]
