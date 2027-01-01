#!/usr/bin/env python3
"""Set the App Store Connect release type to AFTER_APPROVAL for a version (issue #730).

With releaseType == MANUAL (the ASC default) Apple shows the manual "Release"
button after review approval. It was forgotten for the 0.7.37 drafts. This
script runs in CI right after the altool upload and guarantees the version's
releaseType is AFTER_APPROVAL: Apple publishes the app itself right after approval
and the button never appears.

Flow:
  1. ES256 JWT — reuses the battle-tested helper from download_macos_profile
     (stdlib + openssl; aud: appstoreconnect-v1 is the undocumented claim
     Apple requires, without it the API answers 401 NOT_AUTHORIZED).
  2. GET /v1/apps?filter[bundleId]=<bundle_id> → app id (0 or >1 → fail loud).
  3. GET /v1/apps/{app}/appStoreVersions?filter[versionString]=V&filter[platform]=P
     — up to 3 attempts with backoff, because a version can become visible
     asynchronously after the upload.
  4. decide_action on appStoreState:
       - PATCH state   → PATCH /v1/appStoreVersions/{id} {releaseType: AFTER_APPROVAL}
       - NOOP state    → log + exit 0 (idempotent re-runs)
       - no version    → POST /v1/appStoreVersions (create with AFTER_APPROVAL)
       - unknown state → fail loud: a new Apple state is a conscious decision,
                         never a silent PATCH.
  5. POST returns 409 (version appeared between GET and POST, or the slot
     is occupied) → re-GET: found → PATCH; still empty → step 6.
  6. Inflight takeover (uwuwu#3483): an OLDER version of the same platform
     occupies the editable slot — in review, or editable without a review.
     A version in review has its submission cancelled through the API
     (PATCH /v1/reviewSubmissions/{id} {canceled: true}; Apple: the version
     becomes DEVELOPER_REJECTED; both platform jobs run in parallel on one
     submission, so a submission that is already gone is waited for, not
     failed). Then the same version record is renamed to the new string and
     given the freshly uploaded build, What's New of both unreleased
     versions is joined, the release type set, and the version is submitted
     for review again. The same or a newer inflight version is never
     touched: same → treated as "exists" (PATCH), newer → fail loud. An
     approved version waiting for its release and an unknown state fail
     loud with the state named.

Zero external dependencies — Python stdlib + openssl (via the JWT helper).

Usage:
    APPLE_API_KEY_PATH=path/to/AuthKey.p8 \\
    APPLE_API_KEY=KEYID123ABC \\
    APPLE_API_ISSUER=12345678-abcd-... \\
    python3 asc_set_automatic_release.py \\
        --platform IOS --version-string 0.7.38 [--bundle-id net.uwuwu.origa]

Exit codes:
    0 — release type is AFTER_APPROVAL (patched, created, or already released)
    1 — API error, ambiguous app lookup, or unknown appStoreState (fail loud)
"""

from __future__ import annotations

import argparse
import enum
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

# Sibling CI script in the same directory: sys.path[0] is this script's
# directory, so the plain import mirrors how the workflow invokes it.
# An explicit import (vs a copy) fails loudly at startup if the helper
# moves, instead of silently drifting.
from download_macos_profile import create_es256_jwt

ASC_API_BASE = "https://api.appstoreconnect.apple.com/v1"

# How many times to re-fetch the version list before concluding the version
# does not exist (and creating it). ASC processes uploads asynchronously, so
# an auto-created version may lag a bit behind the altool exit.
# v0.8.0 (24.12.2026): the altool auto-created version was still invisible
# after 3 × 20 s on both platforms, the create path ran into a 409, and the
# re-fetch (same 3 × 20 s) saw nothing either. 10 × 15 s bounds the lag at
# 2.5 minutes per fetch.
VERSION_FETCH_ATTEMPTS = 10
VERSION_FETCH_BACKOFF_SECONDS = 15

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

SLOT_POLL_ATTEMPTS = 8
SLOT_POLL_SECONDS = 10

# App Store Connect hard limit for the What's New field.
WHATS_NEW_MAX_CHARS = 4000


class Action(enum.Enum):
    """What to do with the (possibly absent) appStoreVersion."""

    PATCH = "patch"
    NOOP = "noop"
    CREATE = "create"
    UNKNOWN = "unknown"


# States where the version is editable (or waiting for the manual release
# button) — setting releaseType=AFTER_APPROVAL is meaningful. PENDING_DEVELOPER_
# RELEASE is the "approved, waiting for the manual button" state: the PATCH
# is best-effort there (an immediate auto-release from PDR via the REST API
# is NOT verified; if the API rejects or ignores it, the job reddens and the
# release still has the manual fallback — the exact status quo this issue
# removes).
PATCH_STATES = frozenset(
    {
        "PREPARE_FOR_SUBMISSION",
        "WAITING_FOR_REVIEW",
        "IN_REVIEW",
        "PENDING_DEVELOPER_RELEASE",
        "PENDING_APPLE_RELEASE",
        "REJECTED",
        "METADATA_REJECTED",
        "DEVELOPER_REJECTED",
        "INVALID_BINARY",
    }
)

# Terminal states: the version is already live / replaced / withdrawn —
# patching a release type there is meaningless. A re-run of the same tag
# exits 0 (idempotent).
NOOP_STATES = frozenset(
    {
        "READY_FOR_SALE",
        "PROCESSING_FOR_APP_STORE",
        "PREORDER_READY_FOR_SALE",
        "READY_FOR_DISTRIBUTION",
        "REPLACED_WITH_NEW_VERSION",
        "REMOVED_FROM_SALE",
        "DEVELOPER_REMOVED_FROM_SALE",
    }
)

# Known-but-unclassified states, deliberately fail-closed: they depend on
# account-level conditions (contract, export compliance) where an automatic
# PATCH decision would be guesswork.
#   WAITING_FOR_EXPORT_COMPLIANCE, PENDING_CONTRACT


def decide_action(state: str | None) -> Action:
    """Classify an appStoreState (None = version not found)."""
    if state is None:
        return Action.CREATE
    if state in PATCH_STATES:
        return Action.PATCH
    if state in NOOP_STATES:
        return Action.NOOP
    return Action.UNKNOWN


def create_outcome(http_code: int) -> str:
    """Classify the POST /appStoreVersions response code.

    "created"  — draft created with AFTER_APPROVAL, done.
    "conflict" — a version for this (versionString, platform) already exists
                 (it appeared between our GET and POST, or an older
                 unsubmitted version occupies the slot) → re-fetch and patch.
    "error"    — anything else → fail loud.
    """
    if http_code < 300:
        return "created"
    if http_code == 409:
        return "conflict"
    return "error"


def build_create_payload(version_string: str, platform: str, app_id: str) -> dict:
    return {
        "data": {
            "type": "appStoreVersions",
            "attributes": {
                "versionString": version_string,
                "platform": platform,
                "releaseType": RELEASE_TYPE,
            },
            "relationships": {"app": {"data": {"type": "apps", "id": app_id}}},
        }
    }


def build_patch_payload(version_id: str) -> dict:
    return {
        "data": {
            "type": "appStoreVersions",
            "id": version_id,
            "attributes": {"releaseType": RELEASE_TYPE},
        }
    }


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


# ---------------------------------------------------------------------------
# App Store Connect API
# ---------------------------------------------------------------------------


def asc_request(
    url: str,
    jwt_token: str,
    method: str = "GET",
    payload: dict | None = None,
) -> tuple[int, dict | None]:
    """Perform one ASC API call, return (http_code, parsed_body_or_None).

    HTTP >= 400 responses are RETURNED (not raised) so callers can log the
    full body before failing — the same diagnostics convention as the
    upload-rustore workflow and download_macos_profile.py.
    """
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", f"Bearer {jwt_token}")
    req.add_header("Accept", "application/json")
    if data is not None:
        req.add_header("Content-Type", "application/json")

    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as exc:
        body = exc.read().decode("utf-8", errors="replace")
        try:
            return exc.code, json.loads(body)
        except json.JSONDecodeError:
            return exc.code, {"raw": body}


def resolve_app_id(jwt_token: str, bundle_id: str) -> str:
    """Resolve the ASC app id from the bundle identifier. Fail loud otherwise."""
    params = urllib.parse.urlencode({"filter[bundleId]": bundle_id})
    code, body = asc_request(f"{ASC_API_BASE}/apps?{params}", jwt_token)
    if code != 200 or body is None:
        print(
            f"ERROR: GET /apps returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)

    apps = body.get("data", [])
    if len(apps) != 1:
        print(
            "ERROR: expected exactly one app for bundleId "
            f"{bundle_id!r}, got {len(apps)}. "
            f"Response: {json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)

    return apps[0]["id"]


def fetch_versions(
    jwt_token: str, app_id: str, version_string: str, platform: str
) -> list[dict]:
    """Fetch appStoreVersions for (versionString, platform), with retries.

    Retries only cover the "no versions yet" case — ASC may make an
    auto-created version visible asynchronously after the upload. API errors
    fail immediately.
    """
    params = urllib.parse.urlencode(
        {
            "filter[versionString]": version_string,
            "filter[platform]": platform,
        }
    )
    url = f"{ASC_API_BASE}/apps/{app_id}/appStoreVersions?{params}"

    versions: list[dict] = []
    for attempt in range(1, VERSION_FETCH_ATTEMPTS + 1):
        code, body = asc_request(url, jwt_token)
        if code != 200 or body is None:
            print(
                f"ERROR: GET appStoreVersions returned HTTP {code}: "
                f"{json.dumps(body, ensure_ascii=False)}",
                file=sys.stderr,
            )
            raise SystemExit(1)
        versions = body.get("data", [])
        if versions:
            return versions
        if attempt < VERSION_FETCH_ATTEMPTS:
            print(
                f"No appStoreVersion for {version_string}/{platform} yet "
                f"(attempt {attempt}/{VERSION_FETCH_ATTEMPTS}), "
                f"retrying in {VERSION_FETCH_BACKOFF_SECONDS}s…"
            )
            time.sleep(VERSION_FETCH_BACKOFF_SECONDS)
    return versions


def patch_release_type(
    jwt_token: str, version_id: str, version_string: str, platform: str
) -> None:
    """PATCH releaseType=AFTER_APPROVAL on an existing version. Fail loud on error."""
    code, body = asc_request(
        f"{ASC_API_BASE}/appStoreVersions/{version_id}",
        jwt_token,
        method="PATCH",
        payload=build_patch_payload(version_id),
    )
    if code < 300:
        print(
            f"✅ {platform}: version {version_string} "
            f"(id {version_id}) set to releaseType={RELEASE_TYPE}"
        )
        return

    print(
        f"ERROR: PATCH appStoreVersions/{version_id} returned HTTP {code}: "
        f"{json.dumps(body, ensure_ascii=False)}",
        file=sys.stderr,
    )
    if code in (401, 403):
        print(
            "HINT: the ASC API key needs the App Manager (or Admin) role "
            "to patch appStoreVersions. Check the key's role in "
            "App Store Connect → Users and Access → Integration.",
            file=sys.stderr,
        )
    raise SystemExit(1)


def create_version(
    jwt_token: str,
    app_id: str,
    version_string: str,
    platform: str,
    changelog_path: str = "",
) -> None:
    """Create the version with AFTER_APPROVAL; on 409 re-fetch and patch instead.

    409 semantics: the version appeared between our GET and POST (async
    auto-creation), or an older unsubmitted version occupies the editable
    slot. Re-fetch resolves both; if the re-fetch still finds nothing, the
    409 body is the only diagnostic we have — fail loud with it.
    """
    code, body = asc_request(
        f"{ASC_API_BASE}/appStoreVersions",
        jwt_token,
        method="POST",
        payload=build_create_payload(version_string, platform, app_id),
    )
    outcome = create_outcome(code)
    if outcome == "created":
        print(
            f"✅ {platform}: appStoreVersion {version_string} created by CI "
            "with releaseType=AFTER_APPROVAL"
        )
        return
    if outcome != "conflict":
        print(
            f"ERROR: POST appStoreVersions returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        if code in (401, 403):
            print(
                "HINT: the ASC API key needs the App Manager (or Admin) "
                "role to create appStoreVersions.",
                file=sys.stderr,
            )
        raise SystemExit(1)

    # Conflict path: re-fetch; found → patch; still empty → an older inflight
    # version may occupy the slot (uwuwu#3483), take it over; otherwise fail loud.
    print(
        f"POST returned 409 (version already exists or slot occupied), "
        f"re-fetching {version_string}/{platform}…"
    )
    versions = fetch_versions(jwt_token, app_id, version_string, platform)
    if not versions and take_over_inflight_slot(
        jwt_token, app_id, version_string, platform, changelog_path
    ):
        return
    if not versions:
        print(
            "ERROR: POST appStoreVersions returned 409 but the re-fetch "
            f"still found no version for {version_string}/{platform}. "
            f"409 body: {json.dumps(body, ensure_ascii=False)}. "
            "An older unsubmitted version likely occupies the editable "
            "slot — resolve it in App Store Connect.",
            file=sys.stderr,
        )
        raise SystemExit(1)
    patch_release_type(jwt_token, versions[0]["id"], version_string, platform)


def find_inflight_version(
    jwt_token: str, app_id: str, platform: str
) -> tuple[str, str, dict] | None:
    """The version of `platform` that occupies the editable slot, if any.

    Returns (versionString, appStoreState, version_record). At most one
    version of a platform is editable or in flight at a time; the query
    asks ASC for exactly the occupying states.
    """
    params = urllib.parse.urlencode(
        {
            "filter[platform]": platform,
            "filter[appStoreState]": ",".join(sorted(OCCUPYING_STATES)),
            "limit": "200",
        }
    )
    code, body = asc_request(
        f"{ASC_API_BASE}/apps/{app_id}/appStoreVersions?{params}", jwt_token
    )
    if code != 200 or body is None:
        print(
            f"ERROR: GET appStoreVersions (inflight) returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    versions = body.get("data", [])
    if not versions:
        return None
    if len(versions) > 1:
        print(
            f"ERROR: {len(versions)} inflight versions for {platform} — "
            "App Store Connect allows one; resolve it there. "
            f"Response: {json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    record = versions[0]
    attributes = record.get("attributes", {})
    return attributes.get("versionString"), attributes.get("appStoreState"), record


def cancel_version_submission(
    jwt_token: str, app_id: str, platform: str, version_id: str
) -> bool:
    """Cancel the review submission that carries `version_id`.

    Apple: PATCH /v1/reviewSubmissions/{id} with `canceled: true`. Returns
    False — without failing — when there is nothing left to cancel: the
    other platform's job runs in parallel on the same submission
    (uwuwu#3483) and may have cancelled it a moment earlier. The caller
    then waits for the version to become editable anyway. A refusal that
    is not a conflict (401, 403, …) still fails loud.
    """
    params = urllib.parse.urlencode(
        {
            "filter[platform]": platform,
            "filter[state]": ",".join(CANCELLABLE_SUBMISSION_STATES),
            "include": "items",
        }
    )
    code, body = asc_request(f"{ASC_API_BASE}/reviewSubmissions?{params}", jwt_token)
    if code != 200 or body is None:
        print(
            f"ERROR: GET reviewSubmissions returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    submission_id = None
    fellow_items: list[str] = []
    for submission in body.get("data", []):
        items = submission.get("relationships", {}).get("items", {}).get("data", [])
        if any(
            item.get("type") == "appStoreVersions" and item.get("id") == version_id
            for item in items
        ):
            submission_id = submission["id"]
            # One submission may carry the versions of BOTH platforms
            # (uwuwu#3483 review): cancelling it releases the other
            # platform's version too, and that platform's own job then
            # takes its version over from the editable state. Say so in
            # the log instead of leaving it silent.
            fellow_items = [
                f"{item.get('type')} {item.get('id')}"
                for item in items
                if item.get("id") != version_id
            ]
    if submission_id is None:
        print(
            f"{platform}: no live review submission carries version {version_id} "
            "any more — likely cancelled by the other platform's job; waiting "
            "for the version to become editable."
        )
        return False
    payload = {
        "data": {
            "type": "reviewSubmissions",
            "id": submission_id,
            "attributes": {"canceled": True},
        }
    }
    code, body = asc_request(
        f"{ASC_API_BASE}/reviewSubmissions/{submission_id}",
        jwt_token,
        method="PATCH",
        payload=payload,
    )
    if code == 409:
        print(
            f"{platform}: cancel reviewSubmissions/{submission_id} answered 409: "
            f"{json.dumps(body, ensure_ascii=False)} — the submission is being "
            "cancelled (the other platform's job) or Apple refuses; waiting for "
            "the version to become editable."
        )
        return False
    if code >= 300:
        print(
            f"ERROR: cancel reviewSubmissions/{submission_id} returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    print(
        f"{platform}: review submission {submission_id} cancelled"
        + (
            "; it also carried "
            + ", ".join(fellow_items)
            + " — that item leaves the queue with it and is handled by its own job"
            if fellow_items
            else ""
        )
    )


def wait_for_cancelled_version(jwt_token: str, version_id: str, platform: str) -> str:
    """Poll the version until Apple releases it back to the developer."""
    editable = {CANCELLED_STATE, "PREPARE_FOR_SUBMISSION", "REJECTED"}
    state = None
    for attempt in range(1, SLOT_POLL_ATTEMPTS + 1):
        code, body = asc_request(
            f"{ASC_API_BASE}/appStoreVersions/{version_id}", jwt_token
        )
        if code != 200 or body is None:
            print(
                f"ERROR: GET appStoreVersions/{version_id} returned HTTP {code}: "
                f"{json.dumps(body, ensure_ascii=False)}",
                file=sys.stderr,
            )
            raise SystemExit(1)
        state = body.get("data", {}).get("attributes", {}).get("appStoreState")
        if state in editable:
            return state
        if attempt < SLOT_POLL_ATTEMPTS:
            print(
                f"{platform}: version {version_id} is {state}, waiting for "
                f"{CANCELLED_STATE} (attempt {attempt}/{SLOT_POLL_ATTEMPTS})…"
            )
            time.sleep(SLOT_POLL_SECONDS)
    raise SystemExit(
        f"ERROR: {platform}: version {version_id} is still {state} after the "
        f"submission was cancelled — resolve it in App Store Connect."
    )


def find_uploaded_build(
    jwt_token: str, app_id: str, version_string: str, platform: str
) -> str:
    """The newest VALID uploaded build of `version_string` for `platform`.

    ASC processes a fresh upload for a while; the same bounded wait as the
    version fetch covers it.
    """
    params = urllib.parse.urlencode(
        {
            "filter[app]": app_id,
            "filter[preReleaseVersion.versionString]": version_string,
            "include": "preReleaseVersion",
            "sort": "-uploadedDate",
            "limit": "20",
        }
    )
    for attempt in range(1, SLOT_POLL_ATTEMPTS + 1):
        code, body = asc_request(f"{ASC_API_BASE}/builds?{params}", jwt_token)
        if code != 200 or body is None:
            print(
                f"ERROR: GET builds returned HTTP {code}: "
                f"{json.dumps(body, ensure_ascii=False)}",
                file=sys.stderr,
            )
            raise SystemExit(1)
        platforms = {
            included["id"]: included.get("attributes", {}).get("platform")
            for included in body.get("included", [])
            if included.get("type") == "preReleaseVersion"
        }
        for build in body.get("data", []):
            attributes = build.get("attributes", {})
            pre = (
                build.get("relationships", {})
                .get("preReleaseVersion", {})
                .get("data", {})
            )
            if (
                platforms.get(pre.get("id")) != platform
                or attributes.get("expired")
                or attributes.get("processingState") != "VALID"
            ):
                continue
            return build["id"]
        if attempt < SLOT_POLL_ATTEMPTS:
            print(
                f"{platform}: no VALID build {version_string} yet "
                f"(attempt {attempt}/{SLOT_POLL_ATTEMPTS}), retrying…"
            )
            time.sleep(SLOT_POLL_SECONDS)
    raise SystemExit(
        f"ERROR: {platform}: no processed build {version_string} found for the "
        "uploaded release — check the altool upload step."
    )


def submit_for_review(
    jwt_token: str, app_id: str, platform: str, version_id: str
) -> None:
    """Create a review submission with the version and send it to Apple."""
    payload = {
        "data": {
            "type": "reviewSubmissions",
            "attributes": {"platform": platform},
            "relationships": {
                "app": {"data": {"type": "apps", "id": app_id}},
                "items": {"data": [{"type": "appStoreVersions", "id": version_id}]},
            },
        }
    }
    code, body = asc_request(
        f"{ASC_API_BASE}/reviewSubmissions", jwt_token, method="POST", payload=payload
    )
    if code >= 300:
        print(
            f"ERROR: POST reviewSubmissions returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    submission_id = body["data"]["id"]
    code, body = asc_request(
        f"{ASC_API_BASE}/reviewSubmissions/{submission_id}",
        jwt_token,
        method="PATCH",
        payload={
            "data": {
                "type": "reviewSubmissions",
                "id": submission_id,
                "attributes": {"submitted": True},
            }
        },
    )
    if code >= 300:
        print(
            f"ERROR: submit reviewSubmissions/{submission_id} returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        print(
            f"HINT: {platform} version record is already renamed and rebuilt; "
            "press 'Submit for Review' in App Store Connect.",
            file=sys.stderr,
        )
        raise SystemExit(1)
    print(
        f"✅ {platform}: version resubmitted for review ({body['data']['attributes'].get('state')})"
    )


def take_over_inflight_slot(
    jwt_token: str,
    app_id: str,
    version_string: str,
    platform: str,
    changelog_path: str,
) -> bool:
    """Handle an older inflight version that occupies the editable slot.

    Returns True when the slot was taken over (the release now lives in the
    renamed version record, submitted for review). Raises SystemExit with a
    named reason when the slot cannot be taken over; returns False when no
    inflight version explains the conflict.
    """
    inflight = find_inflight_version(jwt_token, app_id, platform)
    inflight_version, inflight_state, record = inflight or (None, None, None)
    decision = decide_takeover(version_string, inflight_version, inflight_state)
    print(
        f"{platform}: inflight slot: "
        f"{inflight_version or 'empty'} ({inflight_state or '-'} → {decision})"
    )
    if decision == "absent":
        return False
    if decision == "same":
        patch_release_type(jwt_token, record["id"], version_string, platform)
        return True
    if decision == "newer":
        print(
            f"ERROR: {platform}: inflight version {inflight_version} is NEWER than "
            f"the release {version_string} — it is left in review, the release is "
            f"not submitted. Remove or release {inflight_version} first.",
            file=sys.stderr,
        )
        raise SystemExit(1)
    if decision == "unknown":
        print(
            f"ERROR: {platform}: inflight version {inflight_version} is in state "
            f"{inflight_state!r}, which is neither in review nor editable nor "
            "approved-waiting — classify it in asc_set_automatic_release.py "
            "(REVIEW_STATES / EDITABLE_SLOT_STATES / APPROVED_WAITING_STATES) "
            "before trusting this step with it.",
            file=sys.stderr,
        )
        raise SystemExit(1)
    if decision == "approved":
        print(
            f"ERROR: {platform}: inflight version {inflight_version} is approved "
            f"and waits for its release ({inflight_state}). There is no review to "
            "cancel and the API path to withdraw it is not documented: release it "
            "or remove it from release in App Store Connect, then re-run the tag.",
            file=sys.stderr,
        )
        raise SystemExit(1)

    version_id = record["id"]
    old_whats_new = record.get("attributes", {}).get("whatsNew")
    state = inflight_state
    if inflight_state in REVIEW_STATES:
        # The two platform jobs run in parallel on one submission: a missing
        # or already-cancelling submission is not an error here, the wait
        # below decides (the version turns editable or the step fails loud).
        cancel_version_submission(jwt_token, app_id, platform, version_id)
        state = wait_for_cancelled_version(jwt_token, version_id, platform)
    build_id = find_uploaded_build(jwt_token, app_id, version_string, platform)
    new_notes = None
    if changelog_path and os.path.isfile(changelog_path):
        new_notes = changelog_section(
            Path(changelog_path).read_text(encoding="utf-8"), version_string
        )
    whats_new = join_whats_new(old_whats_new, new_notes) or whats_new_fallback(
        version_string
    )
    code, body = asc_request(
        f"{ASC_API_BASE}/appStoreVersions/{version_id}",
        jwt_token,
        method="PATCH",
        payload=build_takeover_payload(version_id, version_string, build_id, whats_new),
    )
    if code >= 300:
        print(
            f"ERROR: rename/rebuild appStoreVersions/{version_id} returned HTTP {code}: "
            f"{json.dumps(body, ensure_ascii=False)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    print(
        f"{platform}: version record {version_id} {inflight_version} → {version_string}, "
        f"build {build_id}, state {state}; What's New joined"
    )
    submit_for_review(jwt_token, app_id, platform, version_id)
    return True


def whats_new_fallback(version_string: str) -> str:
    return f"Version {version_string}"


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Set the App Store Connect release type to AFTER_APPROVAL (issue #730)"
        )
    )
    parser.add_argument(
        "--platform",
        required=True,
        choices=["IOS", "MAC_OS"],
        help="ASC platform of the appStoreVersion",
    )
    parser.add_argument(
        "--version-string",
        required=True,
        help="CFBundleShortVersionString of the release (e.g. 0.7.38)",
    )
    parser.add_argument(
        "--bundle-id",
        default="net.uwuwu.origa",
        help="Bundle identifier (default: net.uwuwu.origa)",
    )
    parser.add_argument(
        "--changelog",
        default="CHANGELOG.md",
        help="CHANGELOG.md of the checkout: What's New source for a takeover",
    )
    args = parser.parse_args()

    key_path = os.environ.get("APPLE_API_KEY_PATH", "")
    key_id = os.environ.get("APPLE_API_KEY", "")
    issuer_id = os.environ.get("APPLE_API_ISSUER", "")
    if not all([key_path, key_id, issuer_id]):
        print(
            "ERROR: APPLE_API_KEY_PATH, APPLE_API_KEY, APPLE_API_ISSUER "
            "must all be set",
            file=sys.stderr,
        )
        return 1
    if not os.path.isfile(key_path):
        print(f"ERROR: key file not found: {key_path}", file=sys.stderr)
        return 1

    print("Generating ES256 JWT…")
    jwt_token = create_es256_jwt(key_path, key_id, issuer_id)

    app_id = resolve_app_id(jwt_token, args.bundle_id)
    print(f"App id: {app_id}")

    versions = fetch_versions(jwt_token, app_id, args.version_string, args.platform)
    state = versions[0].get("attributes", {}).get("appStoreState") if versions else None
    action = decide_action(state)
    print(
        f"{args.platform} {args.version_string}: "
        f"state={state or 'not found'} → action={action.value}"
    )

    if action == Action.NOOP:
        print(
            f"✅ Nothing to do — version is already released/replaced (state={state})"
        )
        return 0
    if action == Action.UNKNOWN:
        print(
            f"ERROR: unknown appStoreState {state!r} — classify it in "
            "asc_set_automatic_release.py (PATCH_STATES / NOOP_STATES) "
            "before trusting this step with a new state.",
            file=sys.stderr,
        )
        return 1
    if action == Action.PATCH:
        patch_release_type(
            jwt_token, versions[0]["id"], args.version_string, args.platform
        )
        return 0

    create_version(
        jwt_token,
        app_id,
        args.version_string,
        args.platform,
        args.changelog,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
