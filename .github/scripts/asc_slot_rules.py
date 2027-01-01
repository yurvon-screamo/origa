"""Pure rules of the occupied-slot takeover for asc_set_automatic_release.

No network, no keys: the state groups of an App Store version that occupies
the editable slot of a platform, the decision table, and the payload/What's
New helpers. The App Store Connect calls live in asc_slot_takeover.py;
tests pin this module without any I/O (uwuwu#3483).
"""

from __future__ import annotations

import re

# App Store Connect release type that publishes the version right after
# approval. AUTOMATIC was accepted up to v0.7.35 and is rejected since the
# v0.8.0 tag (409 ENTITY_ERROR.ATTRIBUTE.TYPE: "Expected one of: 'MANUAL',
# 'AFTER_APPROVAL', 'SCHEDULED'"). AFTER_APPROVAL is the Connect UI option
# "Automatically release this version after approval".
RELEASE_TYPE = "AFTER_APPROVAL"

# States that occupy the editable slot of a platform: a newer release
# cannot be created while one of them is live (409
# ENTITY_ERROR.RELATIONSHIP.INVALID, the stable v0.8.2 incident). Three
# groups, each with its own takeover path (uwuwu#3483):
REVIEW_STATES = frozenset({"WAITING_FOR_REVIEW", "IN_REVIEW"})
# Approved by Apple and waiting for a release: no active submission to
# cancel, not editable — Apple's UI can still withdraw it, the API path is
# not documented, so the step reports it instead of guessing.
APPROVED_WAITING_STATES = frozenset(
    {"PENDING_DEVELOPER_RELEASE", "PENDING_APPLE_RELEASE"}
)
# Editable without any review in flight (a draft, a rejected or a
# developer-rejected version): renamed and rebuilt in place, no cancel.
EDITABLE_SLOT_STATES = frozenset(
    {
        "PREPARE_FOR_SUBMISSION",
        "DEVELOPER_REJECTED",
        "REJECTED",
        "METADATA_REJECTED",
        "INVALID_BINARY",
    }
)
OCCUPYING_STATES = REVIEW_STATES | APPROVED_WAITING_STATES | EDITABLE_SLOT_STATES

# appStoreState of the version right after its submission was cancelled.
CANCELLED_STATE = "DEVELOPER_REJECTED"

# States of a review submission Apple's API cancels. READY_FOR_REVIEW is a
# draft (no queue position yet), the other three are in flight.
CANCELLABLE_SUBMISSION_STATES = (
    "READY_FOR_REVIEW",
    "WAITING_FOR_REVIEW",
    "IN_REVIEW",
    "UNRESOLVED_ISSUES",
)

# App Store Connect hard limit for the What's New field.
WHATS_NEW_MAX_CHARS = 4000


def version_key(version_string: str) -> tuple[int, ...]:
    """Numeric key of a version string for comparisons ('0.8.10' > '0.8.9')."""
    return tuple(int(part) for part in re.findall(r"\d+", version_string))


def decide_takeover(
    new_version: str, inflight_version: str | None, inflight_state: str | None
) -> str:
    """Classify the occupant of the editable slot against the release.

    "absent"       — nothing occupies the slot (the 409 has another cause).
    "same"         — the inflight version IS the release: nothing to take over.
    "newer"        — the inflight version is newer than the release: never
                     touched, the caller fails loud.
    "approved"     — an older version is approved and waits for its release:
                     no submission to cancel, not editable; reported, not
                     guessed.
    "unknown"      — a state outside the three groups: the slot decision
                     fails loud with the state named, like decide_action.
    "takeover"     — an older version in review (cancel its submission, then
                     rename, rebuild, resubmit) or editable (rename, rebuild,
                     resubmit right away).
    """
    if inflight_version is None or inflight_state is None:
        return "absent"
    if inflight_version == new_version:
        return "same"
    if version_key(inflight_version) > version_key(new_version):
        return "newer"
    if inflight_state in APPROVED_WAITING_STATES:
        return "approved"
    if (
        inflight_state not in REVIEW_STATES
        and inflight_state not in EDITABLE_SLOT_STATES
    ):
        return "unknown"
    return "takeover"


def join_whats_new(old: str | None, new: str | None) -> str:
    """What's New of two unreleased versions, oldest first, within the limit."""
    parts = [part.strip() for part in (old, new) if part and part.strip()]
    joined = "\n\n".join(parts)
    if len(joined) > WHATS_NEW_MAX_CHARS:
        joined = joined[: WHATS_NEW_MAX_CHARS - 1].rstrip() + "…"
    return joined


def changelog_section(changelog: str, version_string: str) -> str | None:
    """The bullets of `## <version>` in the root CHANGELOG.md, or None."""
    match = re.search(
        rf"^## {re.escape(version_string)}\s*\n(.*?)(?=^## |\Z)",
        changelog,
        flags=re.MULTILINE | re.DOTALL,
    )
    if match is None:
        return None
    lines = [line for line in match.group(1).splitlines() if line.strip()]
    return "\n".join(lines) if lines else None


def build_takeover_payload(
    version_id: str, version_string: str, build_id: str, whats_new: str
) -> dict:
    return {
        "data": {
            "type": "appStoreVersions",
            "id": version_id,
            "attributes": {
                "versionString": version_string,
                "whatsNew": whats_new,
                "releaseType": RELEASE_TYPE,
            },
            "relationships": {"build": {"data": {"type": "builds", "id": build_id}}},
        }
    }
