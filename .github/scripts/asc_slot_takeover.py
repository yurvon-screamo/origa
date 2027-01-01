"""App Store Connect calls of the occupied-slot takeover (uwuwu#3483).

The flow of asc_set_automatic_release.py for the case "an OLDER version of
the platform occupies the editable slot": find it, cancel its review
submission when it is in review, wait until Apple hands it back, rename it
to the release with the uploaded build and submit it again. Pure decisions
and payload shapes live in asc_slot_rules.py; this module only talks to
Apple through asc_request.
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

from asc_set_automatic_release import (
    ASC_API_BASE,
    asc_request,
    patch_release_type,
)
from asc_slot_rules import (
    CANCELLABLE_SUBMISSION_STATES,
    CANCELLED_STATE,
    OCCUPYING_STATES,
    REVIEW_STATES,
    build_takeover_payload,
    changelog_section,
    decide_takeover,
    join_whats_new,
)

SLOT_POLL_ATTEMPTS = 8
SLOT_POLL_SECONDS = 10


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
