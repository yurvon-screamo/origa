"""Unit tests for the ASC release-type automation (issue #730).

The script guarantees the appStoreVersion's releaseType is AUTOMATIC so
Apple publishes right after review approval and the manual "Release" button
never appears (it was forgotten for the 0.7.37 drafts).

Tests are pure: they pin the appStoreState → Action classification table
(unknown Apple states must fail closed, never silently PATCH) and the
request payload shapes. No network, no keys.
"""

from __future__ import annotations

import asc_slot_rules as rules
import asc_slot_takeover as flow
import pytest
from asc_set_automatic_release import (
    NOOP_STATES,
    PATCH_STATES,
    RELEASE_TYPE,
    Action,
    build_create_payload,
    build_patch_payload,
    create_outcome,
    decide_action,
)

# All documented appStoreState values (ASC OpenAPI enum). Every value must be
# consciously classified — a new Apple state reaching decide_action must land
# in UNKNOWN (fail closed), which this table makes visible in review.
ALL_APP_STORE_STATES: frozenset[str] = frozenset(
    {
        "DEVELOPER_REJECTED",
        "DEVELOPER_REMOVED_FROM_SALE",
        "IN_REVIEW",
        "INVALID_BINARY",
        "METADATA_REJECTED",
        "PENDING_APPLE_RELEASE",
        "PENDING_CONTRACT",
        "PENDING_DEVELOPER_RELEASE",
        "PREORDER_READY_FOR_SALE",
        "PREPARE_FOR_SUBMISSION",
        "PROCESSING_FOR_APP_STORE",
        "READY_FOR_DISTRIBUTION",
        "READY_FOR_SALE",
        "REJECTED",
        "REMOVED_FROM_SALE",
        "REPLACED_WITH_NEW_VERSION",
        "WAITING_FOR_EXPORT_COMPLIANCE",
        "WAITING_FOR_REVIEW",
    }
)

# Deliberately unclassified (account-level conditions — contract, export
# compliance): an automatic PATCH decision there would be guesswork. If a
# release ever hits one, classify it consciously first.
FAIL_CLOSED_STATES: frozenset[str] = frozenset(
    {
        "PENDING_CONTRACT",
        "WAITING_FOR_EXPORT_COMPLIANCE",
    }
)


# ---------------------------------------------------------------------------
# Classification table — no gaps, no silent drift
# ---------------------------------------------------------------------------


def test_known_states_partition_is_exhaustive():
    # Every documented state except the fail-closed ones is classified, and
    # the two classification sets don't overlap. A future enum addition by
    # Apple lands in UNKNOWN (exit 1) until classified here.
    assert PATCH_STATES | NOOP_STATES | FAIL_CLOSED_STATES == (ALL_APP_STORE_STATES)
    assert not PATCH_STATES & NOOP_STATES


@pytest.mark.parametrize("state", sorted(PATCH_STATES))
def test_patch_states(state: str):
    assert decide_action(state) == Action.PATCH


@pytest.mark.parametrize("state", sorted(NOOP_STATES))
def test_noop_states(state: str):
    assert decide_action(state) == Action.NOOP


@pytest.mark.parametrize("state", sorted(FAIL_CLOSED_STATES))
def test_fail_closed_states(state: str):
    assert decide_action(state) == Action.UNKNOWN


def test_unknown_state_fails_closed():
    # A state Apple may add in the future must never silently PATCH.
    assert decide_action("SOME_FUTURE_APPLE_STATE") == Action.UNKNOWN


def test_missing_version_creates():
    assert decide_action(None) == Action.CREATE


# ---------------------------------------------------------------------------
# POST outcome classification (create / conflict / fail loud)
# ---------------------------------------------------------------------------


@pytest.mark.parametrize("code", [200, 201])
def test_create_outcome_created(code: int):
    assert create_outcome(code) == "created"


def test_create_outcome_conflict():
    # 409 = version appeared between GET and POST (async auto-creation), or
    # an older unsubmitted version occupies the slot → re-fetch and patch.
    assert create_outcome(409) == "conflict"


@pytest.mark.parametrize("code", [400, 401, 403, 404, 500, 503])
def test_create_outcome_error(code: int):
    assert create_outcome(code) == "error"


# ---------------------------------------------------------------------------
# Payload shapes — the automatic-release contract
# ---------------------------------------------------------------------------

# App Store Connect accepted releaseType=AUTOMATIC up to v0.7.35 (30.09.2026).
# On the v0.8.0 tag (24.12.2026) both platforms answered 409
# ENTITY_ERROR.ATTRIBUTE.TYPE: "'AUTOMATIC' is not a valid value for the
# attribute 'releaseType'. Expected one of: 'MANUAL', 'AFTER_APPROVAL',
# 'SCHEDULED'". AFTER_APPROVAL is the App Store Connect UI option
# "Automatically release this version after approval" — the behaviour this
# script exists to guarantee.
ASC_RELEASE_TYPES: frozenset[str] = frozenset({"MANUAL", "AFTER_APPROVAL", "SCHEDULED"})


def test_release_type_is_in_the_asc_enum():
    # The value is pinned to the enum Apple named in the 409 body. A new
    # name (or a renamed constant) that leaves the enum reddens here before
    # it reddens a release tag.
    assert RELEASE_TYPE in ASC_RELEASE_TYPES
    assert RELEASE_TYPE != "MANUAL"


def test_create_payload_carries_automatic():
    payload = build_create_payload("0.7.38", "IOS", "123456789")
    data = payload["data"]
    assert data["type"] == "appStoreVersions"
    assert data["attributes"] == {
        "versionString": "0.7.38",
        "platform": "IOS",
        "releaseType": "AFTER_APPROVAL",
    }
    assert data["relationships"]["app"]["data"] == {
        "type": "apps",
        "id": "123456789",
    }


def test_patch_payload_carries_automatic_and_id():
    payload = build_patch_payload("987654321")
    assert payload["data"] == {
        "type": "appStoreVersions",
        "id": "987654321",
        "attributes": {"releaseType": "AFTER_APPROVAL"},
    }


# ---------------------------------------------------------------------------
# Inflight takeover (uwuwu#3483): an older version in review occupies the
# editable slot of a stable release
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    ("new", "inflight", "state", "expected"),
    [
        ("0.8.2", None, None, "absent"),
        ("0.8.2", "0.8.2", "WAITING_FOR_REVIEW", "same"),
        ("0.8.2", "0.8.3", "WAITING_FOR_REVIEW", "newer"),
        ("0.8.2", "0.8.10", "IN_REVIEW", "newer"),
        ("0.8.2", "0.8.1", "PREPARE_FOR_SUBMISSION", "takeover"),
        ("0.8.2", "0.8.1", "DEVELOPER_REJECTED", "takeover"),
        ("0.8.2", "0.8.1", "REJECTED", "takeover"),
        ("0.8.2", "0.8.1", "METADATA_REJECTED", "takeover"),
        ("0.8.2", "0.8.1", "INVALID_BINARY", "takeover"),
        ("0.8.2", "0.8.1", "WAITING_FOR_REVIEW", "takeover"),
        ("0.8.2", "0.8.1", "IN_REVIEW", "takeover"),
        ("0.8.2", "0.8.1", "PENDING_DEVELOPER_RELEASE", "approved"),
        ("0.8.2", "0.7.31", "PENDING_APPLE_RELEASE", "approved"),
        ("0.8.2", "0.8.1", "PENDING_CONTRACT", "unknown"),
        ("0.8.2", "0.8.1", "READY_FOR_SALE", "unknown"),
        ("0.8.2", "0.8.1", "SOME_NEW_APPLE_STATE", "unknown"),
    ],
)
def test_decide_takeover(new: str, inflight, state, expected: str):
    assert rules.decide_takeover(new, inflight, state) == expected


def test_version_key_orders_numerically():
    assert rules.version_key("0.8.10") > rules.version_key("0.8.9")
    assert rules.version_key("0.8.2") > rules.version_key("0.7.31")


def test_join_whats_new_keeps_both_and_respects_the_limit():
    assert rules.join_whats_new("Old notes", "New notes") == "Old notes\n\nNew notes"
    assert rules.join_whats_new(None, "New notes") == "New notes"
    assert rules.join_whats_new("", None) == ""
    long = "x" * 3000
    joined = rules.join_whats_new(long, long)
    assert len(joined) == rules.WHATS_NEW_MAX_CHARS
    assert joined.endswith("…")


CHANGELOG = """# Changelog

## Формат

text

## 0.8.2

- Контент приложения загружается с нового адреса.
- Сайт переехал.

## 0.8.1

- Старая заметка.
"""


def test_changelog_section_reads_the_release_bullets_only():
    assert rules.changelog_section(CHANGELOG, "0.8.2") == (
        "- Контент приложения загружается с нового адреса.\n- Сайт переехал."
    )
    assert rules.changelog_section(CHANGELOG, "0.8.9") is None


def test_takeover_payload_renames_rebuilds_and_sets_release_type():
    payload = rules.build_takeover_payload("v1", "0.8.2", "b7", "Notes")
    attributes = payload["data"]["attributes"]
    assert payload["data"]["id"] == "v1"
    assert attributes == {
        "versionString": "0.8.2",
        "whatsNew": "Notes",
        "releaseType": rules.RELEASE_TYPE,
    }
    assert payload["data"]["relationships"]["build"]["data"] == {
        "type": "builds",
        "id": "b7",
    }


class _FakeAsc:
    """Scripted ASC: each call pops the next (http_code, body) answer."""

    def __init__(self, answers):
        self.answers = list(answers)
        self.calls: list[tuple[str, str, str | None]] = []

    def __call__(self, url, jwt_token, method="GET", payload=None):
        self.calls.append((method, url, payload))
        return self.answers.pop(0)

    def methods(self):
        return [
            (m, u.split("apple.com/v1")[-1].split("?")[0]) for m, u, _ in self.calls
        ]


def _inflight(version: str, state: str, whats_new: str = "Old notes"):
    return {
        "data": [
            {
                "id": "old-v",
                "type": "appStoreVersions",
                "attributes": {
                    "versionString": version,
                    "appStoreState": state,
                    "whatsNew": whats_new,
                },
            }
        ]
    }


def test_takeover_cancels_renames_rebuilds_and_resubmits(monkeypatch):
    monkeypatch.setattr(flow.time, "sleep", lambda _: None)
    fake = _FakeAsc(
        [
            (200, _inflight("0.8.1", "WAITING_FOR_REVIEW")),
            (
                200,
                {
                    "data": [
                        {
                            "id": "sub-1",
                            "relationships": {
                                "items": {
                                    "data": [
                                        {"type": "appStoreVersions", "id": "old-v"}
                                    ]
                                }
                            },
                        }
                    ]
                },
            ),
            (200, {"data": {"id": "sub-1", "attributes": {"state": "CANCELING"}}}),
            (
                200,
                {"data": {"attributes": {"appStoreState": "DEVELOPER_REJECTED"}}},
            ),
            (
                200,
                {
                    "data": [
                        {
                            "id": "b-new",
                            "attributes": {
                                "processingState": "VALID",
                                "expired": False,
                            },
                            "relationships": {
                                "preReleaseVersion": {"data": {"id": "pre"}}
                            },
                        }
                    ],
                    "included": [
                        {
                            "type": "preReleaseVersion",
                            "id": "pre",
                            "attributes": {"platform": "IOS"},
                        }
                    ],
                },
            ),
            (200, {"data": {"id": "old-v"}}),
            (
                200,
                {"data": {"id": "sub-2", "attributes": {"state": "READY_FOR_REVIEW"}}},
            ),
            (
                200,
                {
                    "data": {
                        "id": "sub-2",
                        "attributes": {"state": "WAITING_FOR_REVIEW"},
                    }
                },
            ),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)

    assert flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "no-file") is True

    assert fake.methods() == [
        ("GET", "/apps/app/appStoreVersions"),
        ("GET", "/reviewSubmissions"),
        ("PATCH", "/reviewSubmissions/sub-1"),
        ("GET", "/appStoreVersions/old-v"),
        ("GET", "/builds"),
        ("PATCH", "/appStoreVersions/old-v"),
        ("POST", "/reviewSubmissions"),
        ("PATCH", "/reviewSubmissions/sub-2"),
    ]
    cancel = fake.calls[2][2]
    assert cancel == {
        "data": {
            "type": "reviewSubmissions",
            "id": "sub-1",
            "attributes": {"canceled": True},
        }
    }
    rebuild = fake.calls[5][2]
    assert rebuild["data"]["attributes"]["versionString"] == "0.8.2"
    assert rebuild["data"]["attributes"]["whatsNew"] == "Old notes"
    assert rebuild["data"]["relationships"]["build"]["data"]["id"] == "b-new"
    assert fake.calls[6][2]["data"]["relationships"]["items"]["data"] == [
        {"type": "appStoreVersions", "id": "old-v"}
    ]
    assert fake.calls[7][2]["data"]["attributes"] == {"submitted": True}


def test_takeover_joins_whats_new_with_the_changelog(monkeypatch, tmp_path):
    (tmp_path / "CHANGELOG.md").write_text(CHANGELOG, encoding="utf-8")
    assert rules.join_whats_new(
        "Old notes", rules.changelog_section(CHANGELOG, "0.8.2")
    ).startswith("Old notes\n\n- Контент")


def test_review_occupant_waits_when_the_submission_is_already_gone(monkeypatch, capsys):
    # Race of the two platform jobs on one submission: job A cancelled it a
    # moment ago, job B's version still read WAITING_FOR_REVIEW. No live
    # submission is left — B waits for the editable state and takes over.
    monkeypatch.setattr(flow.time, "sleep", lambda _: None)
    fake = _FakeAsc(
        [
            (200, _inflight("0.8.1", "WAITING_FOR_REVIEW")),
            (200, {"data": []}),
            (
                200,
                {
                    "data": {
                        "attributes": {
                            "appStoreState": "DEVELOPER_REJECTED",
                            "whatsNew": "Old notes",
                        }
                    }
                },
            ),
            (
                200,
                {
                    "data": [
                        {
                            "id": "b-new",
                            "attributes": {
                                "processingState": "VALID",
                                "expired": False,
                            },
                            "relationships": {
                                "preReleaseVersion": {"data": {"id": "pre"}}
                            },
                        }
                    ],
                    "included": [
                        {
                            "type": "preReleaseVersion",
                            "id": "pre",
                            "attributes": {"platform": "IOS"},
                        }
                    ],
                },
            ),
            (200, {"data": {"id": "old-v"}}),
            (
                200,
                {"data": {"id": "sub-2", "attributes": {"state": "READY_FOR_REVIEW"}}},
            ),
            (
                200,
                {
                    "data": {
                        "id": "sub-2",
                        "attributes": {"state": "WAITING_FOR_REVIEW"},
                    }
                },
            ),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)
    assert flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "") is True
    assert fake.methods() == [
        ("GET", "/apps/app/appStoreVersions"),
        ("GET", "/reviewSubmissions"),
        ("GET", "/appStoreVersions/old-v"),
        ("GET", "/builds"),
        ("PATCH", "/appStoreVersions/old-v"),
        ("POST", "/reviewSubmissions"),
        ("PATCH", "/reviewSubmissions/sub-2"),
    ]
    assert "likely cancelled by the other platform's job" in capsys.readouterr().out


def test_review_occupant_waits_after_a_conflict_on_cancel(monkeypatch, capsys):
    # Both jobs PATCH the same submission: the second gets a 409 and waits.
    monkeypatch.setattr(flow.time, "sleep", lambda _: None)
    fake = _FakeAsc(
        [
            (200, _inflight("0.8.1", "IN_REVIEW")),
            (
                200,
                {
                    "data": [
                        {
                            "id": "sub-1",
                            "relationships": {
                                "items": {
                                    "data": [
                                        {"type": "appStoreVersions", "id": "old-v"}
                                    ]
                                }
                            },
                        }
                    ]
                },
            ),
            (
                409,
                {
                    "error": {
                        "errors": [
                            {"detail": "Resource cannot be canceled at the moment"}
                        ]
                    }
                },
            ),
            (200, {"data": {"attributes": {"appStoreState": "DEVELOPER_REJECTED"}}}),
            (
                200,
                {
                    "data": [
                        {
                            "id": "b-new",
                            "attributes": {
                                "processingState": "VALID",
                                "expired": False,
                            },
                            "relationships": {
                                "preReleaseVersion": {"data": {"id": "pre"}}
                            },
                        }
                    ],
                    "included": [
                        {
                            "type": "preReleaseVersion",
                            "id": "pre",
                            "attributes": {"platform": "IOS"},
                        }
                    ],
                },
            ),
            (200, {"data": {"id": "old-v"}}),
            (
                200,
                {"data": {"id": "sub-2", "attributes": {"state": "READY_FOR_REVIEW"}}},
            ),
            (
                200,
                {
                    "data": {
                        "id": "sub-2",
                        "attributes": {"state": "WAITING_FOR_REVIEW"},
                    }
                },
            ),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)
    assert flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "") is True
    assert ("PATCH", "/reviewSubmissions/sub-1") in fake.methods()
    assert "answered 409" in capsys.readouterr().out


def test_takeover_fails_loud_when_the_version_never_turns_editable(monkeypatch):
    monkeypatch.setattr(flow.time, "sleep", lambda _: None)
    fake = _FakeAsc(
        [(200, _inflight("0.8.1", "WAITING_FOR_REVIEW")), (200, {"data": []})]
    )
    answers = [
        (200, {"data": {"attributes": {"appStoreState": "WAITING_FOR_REVIEW"}}})
    ] * flow.SLOT_POLL_ATTEMPTS
    fake.answers.extend(answers)
    monkeypatch.setattr(flow, "asc_request", fake)
    with pytest.raises(SystemExit):
        flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "")


def test_takeover_fails_loud_on_an_unknown_occupant_state(monkeypatch, capsys):
    fake = _FakeAsc([(200, _inflight("0.8.1", "SOME_NEW_APPLE_STATE"))])
    monkeypatch.setattr(flow, "asc_request", fake)
    with pytest.raises(SystemExit):
        flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "")
    assert "'SOME_NEW_APPLE_STATE'" in capsys.readouterr().err
    assert fake.methods() == [("GET", "/apps/app/appStoreVersions")]


def test_takeover_leaves_a_newer_inflight_version_alone(monkeypatch):
    fake = _FakeAsc([(200, _inflight("0.8.3", "WAITING_FOR_REVIEW"))])
    monkeypatch.setattr(flow, "asc_request", fake)
    with pytest.raises(SystemExit):
        flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "")
    assert fake.methods() == [("GET", "/apps/app/appStoreVersions")]


def test_takeover_reports_an_approved_occupant_instead_of_guessing(monkeypatch, capsys):
    fake = _FakeAsc([(200, _inflight("0.8.1", "PENDING_DEVELOPER_RELEASE"))])
    monkeypatch.setattr(flow, "asc_request", fake)
    with pytest.raises(SystemExit):
        flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "")
    assert fake.methods() == [("GET", "/apps/app/appStoreVersions")]
    err = capsys.readouterr().err
    assert "is approved and waits for its release (PENDING_DEVELOPER_RELEASE)" in err
    assert "release it or remove it from release" in err


def test_takeover_absent_slot_returns_false(monkeypatch):
    fake = _FakeAsc([(200, {"data": []})])
    monkeypatch.setattr(flow, "asc_request", fake)
    assert flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "") is False


def test_takeover_reports_a_non_conflict_refusal_to_cancel(monkeypatch, capsys):
    fake = _FakeAsc(
        [
            (200, _inflight("0.8.1", "WAITING_FOR_REVIEW")),
            (
                200,
                {
                    "data": [
                        {
                            "id": "sub-1",
                            "relationships": {
                                "items": {
                                    "data": [
                                        {"type": "appStoreVersions", "id": "old-v"}
                                    ]
                                }
                            },
                        }
                    ]
                },
            ),
            (403, {"error": {"errors": [{"detail": "not allowed"}]}}),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)
    with pytest.raises(SystemExit):
        flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "")
    assert "cancel reviewSubmissions/sub-1 returned HTTP 403" in capsys.readouterr().err
    # nothing was edited after the refusal
    assert all(
        m == "GET" or u.startswith("/reviewSubmissions") for m, u in fake.methods()
    )


def test_takeover_of_an_editable_occupant_skips_the_cancel(monkeypatch, capsys):
    # A developer-rejected or draft version has no submission in flight:
    # the record is renamed and rebuilt in place, nothing is cancelled.
    monkeypatch.setattr(flow.time, "sleep", lambda _: None)
    fake = _FakeAsc(
        [
            (200, _inflight("0.8.1", "DEVELOPER_REJECTED", "Draft notes")),
            (
                200,
                {
                    "data": [
                        {
                            "id": "b-new",
                            "attributes": {
                                "processingState": "VALID",
                                "expired": False,
                            },
                            "relationships": {
                                "preReleaseVersion": {"data": {"id": "pre"}}
                            },
                        }
                    ],
                    "included": [
                        {
                            "type": "preReleaseVersion",
                            "id": "pre",
                            "attributes": {"platform": "IOS"},
                        }
                    ],
                },
            ),
            (200, {"data": {"id": "old-v"}}),
            (
                200,
                {"data": {"id": "sub-2", "attributes": {"state": "READY_FOR_REVIEW"}}},
            ),
            (
                200,
                {
                    "data": {
                        "id": "sub-2",
                        "attributes": {"state": "WAITING_FOR_REVIEW"},
                    }
                },
            ),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)
    assert flow.take_over_inflight_slot("jwt", "app", "0.8.2", "IOS", "") is True
    assert fake.methods() == [
        ("GET", "/apps/app/appStoreVersions"),
        ("GET", "/builds"),
        ("PATCH", "/appStoreVersions/old-v"),
        ("POST", "/reviewSubmissions"),
        ("PATCH", "/reviewSubmissions/sub-2"),
    ]
    assert "cancelled" not in capsys.readouterr().out


def test_cancel_names_the_other_items_of_a_shared_submission(monkeypatch, capsys):
    # Both platforms in ONE submission (the v0.8.2 incident): the cancel
    # releases the other platform's version too — the log must say so.
    fake = _FakeAsc(
        [
            (
                200,
                {
                    "data": [
                        {
                            "id": "sub-shared",
                            "relationships": {
                                "items": {
                                    "data": [
                                        {"type": "appStoreVersions", "id": "mac-v"},
                                        {"type": "appStoreVersions", "id": "ios-v"},
                                    ]
                                }
                            },
                        }
                    ]
                },
            ),
            (200, {"data": {"id": "sub-shared", "attributes": {"state": "CANCELING"}}}),
        ]
    )
    monkeypatch.setattr(flow, "asc_request", fake)
    flow.cancel_version_submission("jwt", "app", "IOS", "ios-v")
    out = capsys.readouterr().out
    assert "review submission sub-shared cancelled" in out
    assert "it also carried appStoreVersions mac-v" in out
