"""Promotion core on a fake transport (uwuwu #3578 slice 4).

The transport is the external system (dev bucket reads, prod writes), so
it is faked; the list building, verification-before-write, copy planning,
archive/manifest order and rollback are exercised black-box against it.
"""

from __future__ import annotations

import hashlib
import json
from types import SimpleNamespace

import deploy_cdn
import promote_cdn
import pytest
from promote_cdn import PromotionError


def _hash(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class FakeTransport:
    def __init__(
        self,
        dev: dict[str, bytes] | None = None,
        prod: dict[str, bytes] | None = None,
    ) -> None:
        self.dev = dict(dev or {})
        self.prod = dict(prod or {})
        self.writes: list[tuple[str, str]] = []  # (key, cache_control) in order

    def dev_get_bytes(self, key: str) -> bytes:
        return self.dev[key]

    def dev_head(self, key: str) -> int | None:
        data = self.dev.get(key)
        return len(data) if data is not None else None

    def dev_hash(self, key: str) -> str:
        return _hash(self.dev[key])

    def prod_head(self, key: str) -> int | None:
        data = self.prod.get(key)
        return len(data) if data is not None else None

    def prod_hash(self, key: str) -> str:
        return _hash(self.prod[key])

    def prod_get(self, key: str) -> bytes:
        if key not in self.prod:
            raise PromotionError(f"prod GET {key}: NoSuchKey")
        return self.prod[key]

    def copy_to_prod(self, key: str, cache_control: str) -> None:
        self.prod[key] = self.dev[key]
        self.writes.append((key, cache_control))

    def prod_put_bytes(self, key: str, data: bytes, cache_control: str) -> None:
        self.prod[key] = data
        self.writes.append((key, cache_control))


def _world() -> tuple[FakeTransport, dict[str, object], dict[str, object]]:
    """A dev bucket holding every static client file plus one sync object."""
    dev: dict[str, bytes] = {}
    files: dict[str, str] = {}
    for key in deploy_cdn.VERSIONED_FILES:
        body = f"v:{key}".encode()
        dev[key] = body
        files[key] = _hash(body)
    dev["pitch/audio/abc.opus"] = b"voice"
    client_manifest = {"version": 1, "generated_at": "t", "files": files}
    sync_manifest = {
        "version": 1,
        "generated_at": "t",
        "files": {
            "pitch/audio/abc.opus": {"size": 5},
            "phrases/data/chunk.json": {
                "size": 4,
                "sha256": _hash(b"data"),
            },
        },
    }
    dev["phrases/data/chunk.json"] = b"data"
    return FakeTransport(dev), client_manifest, sync_manifest


def _media(key: str = "media/app-store-ipad/home-deadbeef.png", body: bytes = b"png"):
    return SimpleNamespace(key=key, bytes=len(body), sha256=_hash(body))


def test_lists_reject_dev_manifest_keys_outside_the_tag_list():
    _transport, client_manifest, sync_manifest = _world()
    files = dict(client_manifest["files"])  # type: ignore[arg-type]
    files["stray/branch-only.json"] = _hash(b"x")
    with pytest.raises(PromotionError, match="outside the tag"):
        promote_cdn.build_items({"files": files}, sync_manifest, [])


def test_lists_accept_the_dynamic_families():
    transport, client_manifest, sync_manifest = _world()
    files = dict(client_manifest["files"])  # type: ignore[arg-type]
    for key in ("examples/data/s0042.json", "well_known_set/duolingo/n5.json"):
        transport.dev[key] = b"dyn"
        files[key] = _hash(b"dyn")
    items, client_files = promote_cdn.build_items({"files": files}, sync_manifest, [])
    assert set(client_files) >= {"examples/data/s0042.json"}
    assert "well_known_set/duolingo/n5.json" in items


def test_lists_reject_a_missing_static_file():
    _, client_manifest, sync_manifest = _world()
    files = dict(client_manifest["files"])  # type: ignore[arg-type]
    del files[deploy_cdn.VERSIONED_FILES[0]]
    with pytest.raises(PromotionError, match="lacks"):
        promote_cdn.build_items({"files": files}, sync_manifest, [])


def test_apply_copies_missing_archives_then_publishes_manifest_last():
    transport, client_manifest, sync_manifest = _world()
    media = _media()
    transport.dev[media.key] = b"png"
    # Production already holds two client objects byte-identical.
    held = deploy_cdn.VERSIONED_FILES[:2]
    for key in held:
        transport.prod[key] = transport.dev[key]
    items, client_files = promote_cdn.build_items(
        client_manifest, sync_manifest, [media]
    )

    summary = promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    copied_keys = [key for key, _ in transport.writes]
    assert summary["copied"] == len(items) - len(held)
    assert not any(key in copied_keys for key in held)
    # Archive before the client manifest, manifest last.
    assert copied_keys[-2:] == ["manifests/v9.9.9.json", "manifest.json"]
    archive = json.loads(transport.prod["manifests/v9.9.9.json"])
    assert archive["files"] == client_files
    assert transport.prod["manifest.json"] == transport.prod["manifests/v9.9.9.json"]
    assert transport.prod["pitch/audio/abc.opus"] == b"voice"
    assert transport.prod[media.key] == b"png"
    media_cc = dict(transport.writes)[media.key]
    assert media_cc == "public, max-age=31536000, immutable"
    manifest_cc = dict(transport.writes)["manifest.json"]
    assert manifest_cc == "no-cache"


def test_apply_is_idempotent():
    transport, client_manifest, sync_manifest = _world()
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")
    transport.writes.clear()

    summary = promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert summary["copied"] == 0


def test_failed_verification_writes_nothing():
    transport, client_manifest, sync_manifest = _world()
    transport.dev["phrases/data/chunk.json"] = b"tampered!"
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    before = dict(transport.prod)

    with pytest.raises(PromotionError, match="verification failed"):
        promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert transport.prod == before
    assert transport.writes == []


def test_size_only_item_with_same_size_is_not_re_copied():
    """The named residual (uwuwu #3578): a size-only object present in prod
    at the same size is trusted, exactly as the deploy diff trusts it."""
    transport, client_manifest, sync_manifest = _world()
    transport.prod["pitch/audio/abc.opus"] = b"other"  # same size, other bytes
    items, _ = promote_cdn.build_items(client_manifest, sync_manifest, [])

    assert "pitch/audio/abc.opus" not in promote_cdn.plan_copies(transport, items)


def test_rollback_republishes_the_archive_byte_identical():
    transport, client_manifest, _ = _world()
    client_files = dict(client_manifest["files"])  # type: ignore[arg-type]
    payload = (
        json.dumps(
            {"version": 1, "generated_at": "t0", "files": client_files}, indent=2
        ).encode()
        + b"\n"
    )
    transport.prod["manifests/pre-cutover.json"] = payload
    for key in client_files:
        transport.prod[key] = transport.dev[key]

    count = promote_cdn.apply_rollback(transport, "pre-cutover", dry_run=False)

    assert count == len(client_files)
    assert transport.prod["manifest.json"] == payload


def test_rollback_refuses_when_a_listed_object_is_absent():
    transport, _, _ = _world()
    payload = json.dumps(
        {"version": 1, "files": {"grammar/grammar_v3.json": "x"}}
    ).encode()
    transport.prod["manifests/v1.json"] = payload

    with pytest.raises(PromotionError, match="rollback refused"):
        promote_cdn.apply_rollback(transport, "v1", dry_run=False)

    assert "manifest.json" not in transport.prod


def test_retrying_recovers_from_transient_failures(monkeypatch):
    """One dropped connection must not red the release (live find, 2027-01-02)."""
    import urllib.error

    monkeypatch.setattr(promote_cdn.time, "sleep", lambda _s: None)
    calls = {"n": 0}

    def flaky() -> str:
        calls["n"] += 1
        if calls["n"] < 3:
            raise urllib.error.URLError("connection reset")
        return "ok"

    assert promote_cdn._retrying("HEAD x", flaky) == "ok"
    assert calls["n"] == 3


def test_retrying_does_not_retry_http_verdicts(monkeypatch):
    import urllib.error

    monkeypatch.setattr(promote_cdn.time, "sleep", lambda _s: None)
    calls = {"n": 0}

    def verdict() -> None:
        calls["n"] += 1
        raise urllib.error.HTTPError("u", 403, "Forbidden", None, None)  # type: ignore[arg-type]

    with pytest.raises(urllib.error.HTTPError):
        promote_cdn._retrying("HEAD x", verdict)
    assert calls["n"] == 1


def test_apply_copies_stale_client_object_from_previous_release():
    """High 1 (re-review): prod holds the previous release's bytes under a
    mutable client key; promotion must overwrite, not trust presence."""
    transport, client_manifest, sync_manifest = _world()
    key = "grammar/grammar_v3.json"
    transport.prod[key] = b"old-release-bytes"
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])

    promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert transport.prod[key] == transport.dev[key]


def test_apply_copies_same_size_client_object_with_wrong_bytes():
    """Same size, different bytes: only the prod hash check sees it."""
    transport, client_manifest, sync_manifest = _world()
    key = "grammar/grammar_v3.json"
    good = transport.dev[key]
    transport.prod[key] = b"X" * len(good)
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])

    promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert transport.prod[key] == good


def test_second_promotion_of_same_tag_is_a_noop():
    """The twin release workflow finds archive+manifest already published
    and must not redo downloads or rewrites (Low 7)."""
    transport, client_manifest, sync_manifest = _world()
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")
    transport.writes.clear()
    manifest_before = transport.prod["manifest.json"]

    summary = promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert summary["already_promoted"] == 1
    assert summary["copied"] == 0
    assert transport.writes == []
    assert transport.prod["manifest.json"] is manifest_before


def test_rollback_dry_run_writes_nothing():
    """`--rollback --dry-run` verifies the archive but must not republish:
    the workflow's dry-run input is the only safe probe of a rollback."""
    transport, client_manifest, _ = _world()
    client_files = dict(client_manifest["files"])  # type: ignore[arg-type]
    payload = json.dumps({"version": 1, "files": client_files}, indent=2).encode()
    transport.prod["manifests/pre-cutover.json"] = payload
    for key in client_files:
        transport.prod[key] = transport.dev[key]

    count = promote_cdn.apply_rollback(transport, "pre-cutover", dry_run=True)

    assert count == len(client_files)
    assert "manifest.json" not in transport.prod
    assert transport.writes == []


def test_apply_refuses_when_a_dev_object_is_missing():
    """A listed object absent from dev reddens the promotion before any
    write: the previous release never rests on a hole in the tag's list."""
    transport, client_manifest, sync_manifest = _world()
    del transport.dev["pitch/audio/abc.opus"]
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    before = dict(transport.prod)

    with pytest.raises(PromotionError, match="verification failed"):
        promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert transport.prod == before
    assert transport.writes == []


def test_repromotion_after_rollback_is_not_a_noop():
    """After a rollback the archive still matches the tag but the live
    manifest does not: the fast path must not skip the re-promotion."""
    transport, client_manifest, sync_manifest = _world()
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")
    rolled = {"grammar/grammar_v3.json": _hash(b"pre-cutover-grammars")}
    payload = json.dumps({"version": 1, "files": rolled}, indent=2).encode()
    transport.prod["manifests/pre-cutover.json"] = payload
    promote_cdn.apply_rollback(transport, "pre-cutover", dry_run=False)
    transport.writes.clear()

    summary = promote_cdn.apply_promotion(transport, items, client_files, "v9.9.9")

    assert summary["already_promoted"] == 0
    republished = json.loads(transport.prod["manifest.json"])
    assert republished["files"] == client_files


def test_unsafe_tag_is_refused():
    transport, client_manifest, sync_manifest = _world()
    items, client_files = promote_cdn.build_items(client_manifest, sync_manifest, [])
    with pytest.raises(PromotionError, match="unsafe tag"):
        promote_cdn.apply_promotion(transport, items, client_files, "../manifest")
    with pytest.raises(PromotionError, match="unsafe tag"):
        promote_cdn.apply_rollback(transport, "a/b", dry_run=True)
