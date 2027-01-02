"""Promote CDN content from the dev bucket to production on a release tag.

The promotion job (``.github/workflows/_promote-cdn.yml``, uwuwu #3578) is
the only writer of the production bucket. It never copies the dev bucket
wholesale — agents deploy unmerged branch content there — it promotes
exactly three lists, all read from the tag's own inputs:

- **client manifest**: keys the tag's code ships (``VERSIONED_FILES`` plus
  the dynamic families :func:`deploy_cdn.collect_versioned_files` derives:
  ``examples/data/sNNNN.json`` chunks and ``well_known_set/**/*.json``),
  hashes from the dev ``manifest.json``. A dev-manifest key outside those
  families reddens the release before anything is written.
- **sync manifest**: ``sync-manifest.json`` the last full deploy wrote to
  dev — every ``SYNC_DIRS`` object with its size, and its sha256 for the
  mutable families. Promotion verifies by HEAD (size) and, where a hash is
  recorded, by download (sha256). No bucket listing, no hashing the audio
  fleet: content-addressed keys are trusted by name plus size.
- **media registry**: ``docs/media/store-assets.json`` of the tag, verified
  against dev by size and sha256 download.

Verification finishes before the first write. ``--apply`` copies only what
production lacks or holds at a different size or sha256, archives the client manifest
as ``manifests/<tag>.json``, and writes ``manifest.json`` last. A failed
verification leaves the production manifest byte-identical.

Rollback (``--rollback <tag>``) reads the archive back and republishes it
as ``manifest.json`` after checking every listed object still exists in
production. The pre-cutover archive ``manifests/pre-cutover.json`` makes
the first release rollback-able too.

Dev is read over its public HTTPS address (no credentials); production
writes use ``CDN_PROD_ACCESS_KEY_ID`` / ``CDN_PROD_SECRET_ACCESS_KEY``.
"""

from __future__ import annotations

import argparse
import hashlib
import http.client
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from io import BytesIO
from pathlib import Path
from typing import BinaryIO, Final, Protocol

import _cdn_cache
import _cdn_s3
import deploy_cdn
from _media_registry import Asset, assets_from_registry, read_registry

DEV_BASE_URL: Final = _cdn_s3.DEV_BASE_URL
PROD_BASE_URL: Final = _cdn_s3.PROD_BASE_URL
PROD_BUCKET: Final = _cdn_s3.PROD_BUCKET
S3_ENDPOINT: Final = _cdn_s3.S3_ENDPOINT
# Manifest-shaped reads (dev_get_bytes/prod_get) are kilobytes; the cap
# keeps a rogue key from streaming a whole bucket into memory.
MAX_MANIFEST_BYTES: Final = 64 * 1024 * 1024
_TAG_RE: Final = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]*$")
WORKERS: Final = 16
DOWNLOAD_CHUNK: Final = 64 * 1024

_EXAMPLE_CHUNK: Final = re.compile(r"^examples/data/s[0-9]{4}\.json$")


class PromotionError(Exception):
    """A promotion precondition failed; nothing was written."""


class Item:
    """One object to verify against dev and, when needed, copy to prod."""

    __slots__ = ("key", "sha256", "size", "source")

    def __init__(
        self, key: str, size: int | None, sha256: str | None, source: str
    ) -> None:
        self.key = key
        self.size = size
        self.sha256 = sha256
        self.source = source


class Transport(Protocol):
    """Dev reads (public HTTPS) and prod reads/writes (secret-gated)."""

    def dev_get_bytes(self, key: str) -> bytes: ...

    def dev_head(self, key: str) -> int | None: ...

    def dev_hash(self, key: str) -> str: ...

    def prod_head(self, key: str) -> int | None: ...

    def prod_hash(self, key: str) -> str: ...

    def prod_get(self, key: str) -> bytes: ...

    def copy_to_prod(self, key: str, cache_control: str) -> None: ...

    def prod_put_bytes(self, key: str, data: bytes, cache_control: str) -> None: ...


def _env(name: str) -> str:
    # ADR-024: an empty env value counts as unset.
    return os.environ.get(name) or ""


def _is_dynamic_manifest_key(key: str) -> bool:
    """The dynamic families of ``collect_versioned_files`` (deploy_cdn)."""
    if _EXAMPLE_CHUNK.match(key):
        return True
    return key.startswith("well_known_set/") and key.endswith(".json")


def _files_map(payload: object, origin: str) -> dict[str, object]:
    files = payload.get("files") if isinstance(payload, dict) else None
    if not isinstance(files, dict) or not files:
        raise PromotionError(f"{origin}: no valid 'files' map")
    return files


def _client_list(client_manifest: object) -> dict[str, str]:
    """Dev client-manifest keys restricted to the tag's own list."""
    static = set(deploy_cdn.VERSIONED_FILES)
    dev_files = _files_map(client_manifest, "dev manifest.json")
    client_files: dict[str, str] = {}
    extra: list[str] = []
    for key, digest in dev_files.items():
        if not isinstance(key, str) or not isinstance(digest, str):
            raise PromotionError("dev manifest.json: non-string key or hash")
        client_files[key] = digest
        if key not in static and not _is_dynamic_manifest_key(key):
            extra.append(key)
    if extra:
        raise PromotionError(
            "dev manifest.json carries keys outside the tag's client list "
            f"(refusing to guess): {sorted(extra)[:10]}"
            + (f" (+{len(extra) - 10} more)" if len(extra) > 10 else "")
        )
    missing = sorted(static - set(client_files))
    if missing:
        raise PromotionError(
            f"dev manifest.json lacks {len(missing)} tag file(s): {missing[:10]}"
        )
    return client_files


def _sync_list(sync_manifest: object) -> list[Item]:
    sync_files = _files_map(sync_manifest, "dev sync-manifest.json")
    items: list[Item] = []
    for key, entry in sync_files.items():
        if not isinstance(key, str) or not isinstance(entry, dict):
            raise PromotionError(f"dev sync-manifest.json: bad entry {key!r}")
        size = entry.get("size")
        digest = entry.get("sha256")
        if not isinstance(size, int) or (
            digest is not None and not isinstance(digest, str)
        ):
            raise PromotionError(f"dev sync-manifest.json: bad entry for {key}")
        items.append(Item(key, size, digest, "sync"))
    return items


def _merge(items: dict[str, Item], incoming: Iterable[Item]) -> None:
    for item in incoming:
        held = items.get(item.key)
        if held is None:
            items[item.key] = item
            continue
        if held.size is not None and item.size is not None and held.size != item.size:
            raise PromotionError(
                f"{item.key}: size disagreement between promotion lists "
                f"({held.size} vs {item.size})"
            )
        if held.size is None:
            held.size = item.size
        if held.sha256 is None:
            held.sha256 = item.sha256
        elif item.sha256 is not None and held.sha256 != item.sha256:
            raise PromotionError(f"{item.key}: sha256 disagreement between lists")


def build_items(
    client_manifest: object,
    sync_manifest: object,
    media_assets: Iterable[Asset],
) -> tuple[dict[str, Item], dict[str, str]]:
    """Merge the three promotion lists; refuse anything outside them."""
    client_files = _client_list(client_manifest)
    items: dict[str, Item] = {}
    _merge(
        items,
        (Item(key, None, client_files[key], "client") for key in sorted(client_files)),
    )
    _merge(items, _sync_list(sync_manifest))
    _merge(
        items,
        (Item(a.key, a.bytes, a.sha256, "media") for a in media_assets),
    )
    return items, client_files


def _verify_one(transport: Transport, item: Item) -> str | None:
    head = transport.dev_head(item.key)
    if head is None:
        return f"{item.key}: missing in dev"
    if item.size is None:
        # Client-list items carry no size in the manifest; the dev HEAD
        # size is what prod must match (review round 1, High 1).
        item.size = head
    if item.size is not None and head != item.size:
        return f"{item.key}: size in dev is {head}, list says {item.size}"
    if item.sha256 is not None:
        digest = transport.dev_hash(item.key)
        if digest != item.sha256:
            return f"{item.key}: sha256 in dev is {digest}, list says {item.sha256}"
    return None


def verify_items(transport: Transport, items: dict[str, Item]) -> list[str]:
    """Verify every item against dev. Returns failure lines (empty = ok)."""
    failures: list[str] = []
    ordered = [items[key] for key in sorted(items)]
    with ThreadPoolExecutor(max_workers=WORKERS) as pool:
        for failure in pool.map(lambda item: _verify_one(transport, item), ordered):
            if failure is not None:
                failures.append(failure)
    return failures


def plan_copies(transport: Transport, items: dict[str, Item]) -> list[str]:
    """Keys production lacks or holds stale (sorted).

    Stale means: size differs from the verified dev size, or — for items
    with a recorded sha256 outside the content-addressed media list — the
    prod object's own hash differs. Size alone cannot see a same-size
    content change in a mutable-by-name object (the re-review High 1).
    """

    def needs_copy(item: Item) -> bool:
        head = transport.prod_head(item.key)
        if head is None:
            return True
        if item.size is not None and head != item.size:
            return True
        if item.sha256 is not None and item.source != "media":
            return transport.prod_hash(item.key) != item.sha256
        return False

    ordered = [items[key] for key in sorted(items)]
    with ThreadPoolExecutor(max_workers=WORKERS) as pool:
        flags = list(pool.map(needs_copy, ordered))
    return [item.key for item, flag in zip(ordered, flags, strict=True) if flag]


def _client_manifest_bytes(client_files: dict[str, str], generated_at: str) -> bytes:
    manifest = {
        "version": deploy_cdn.MANIFEST_VERSION,
        "generated_at": generated_at,
        "files": dict(sorted(client_files.items())),
    }
    text = json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
    return text.encode("utf-8")


def _cache_control_for(item: Item) -> str:
    if item.source == "media":
        return _cdn_cache.IMMUTABLE
    return _cdn_cache.cache_control_for(item.key)


def _validate_tag(tag: str) -> None:
    if not _TAG_RE.match(tag) or ".." in tag:
        raise PromotionError(f"unsafe tag {tag!r}: expected a plain release tag")


def _files_equal(payload: bytes, client_files: dict[str, str]) -> bool:
    try:
        parsed = json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError):
        return False
    files = parsed.get("files") if isinstance(parsed, dict) else None
    return files == client_files


def _already_promoted(
    transport: Transport, client_files: dict[str, str], tag: str
) -> bool:
    """True when the twin workflow already promoted this exact tag.

    Both release workflows fire on one tag and serialize on the
    cdn-promote group; the second run finds its own archive and manifest
    already published (archive is written only after copies complete, the
    manifest last) and must not redo the verification downloads.
    """
    try:
        archive = transport.prod_get(f"manifests/{tag}.json")
        manifest = transport.prod_get("manifest.json")
    except PromotionError:
        return False
    return _files_equal(archive, client_files) and _files_equal(manifest, client_files)


def apply_promotion(
    transport: Transport,
    items: dict[str, Item],
    client_files: dict[str, str],
    tag: str,
) -> dict[str, int]:
    """Verify, copy the missing, archive, publish the manifest last."""
    _validate_tag(tag)
    if _already_promoted(transport, client_files, tag):
        return {
            "verified": len(items),
            "copied": 0,
            "manifest_keys": len(client_files),
            "already_promoted": 1,
        }
    failures = verify_items(transport, items)
    if failures:
        shown = "\n".join(f"  {line}" for line in failures[:20])
        more = f"\n  (+{len(failures) - 20} more)" if len(failures) > 20 else ""
        raise PromotionError(
            f"verification failed ({len(failures)} item(s)); nothing written:\n{shown}{more}"
        )
    copies = plan_copies(transport, items)
    for key in copies:
        transport.copy_to_prod(key, _cache_control_for(items[key]))
    generated_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    payload = _client_manifest_bytes(client_files, generated_at)
    archive_key = f"manifests/{tag}.json"
    transport.prod_put_bytes(
        archive_key, payload, _cdn_cache.cache_control_for(archive_key)
    )
    transport.prod_put_bytes("manifest.json", payload, _cdn_cache.NO_CACHE)
    return {
        "verified": len(items),
        "copied": len(copies),
        "manifest_keys": len(client_files),
        "already_promoted": 0,
    }


def apply_rollback(transport: Transport, tag: str, dry_run: bool) -> int:
    """Republish ``manifests/<tag>.json`` as the client manifest."""
    _validate_tag(tag)
    payload = transport.prod_get(f"manifests/{tag}.json")
    try:
        parsed = json.loads(payload.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PromotionError(f"manifests/{tag}.json is not valid JSON: {exc}") from exc
    files = _files_map(parsed, f"manifests/{tag}.json")

    def missing_key(key: object) -> str | None:
        text = str(key)
        return text if transport.prod_head(text) is None else None

    with ThreadPoolExecutor(max_workers=WORKERS) as pool:
        missing = [m for m in pool.map(missing_key, sorted(files)) if m is not None]
    if missing:
        raise PromotionError(
            f"rollback refused: {len(missing)} object(s) of "
            f"manifests/{tag}.json are absent from production: {missing[:10]}"
        )
    if not dry_run:
        transport.prod_put_bytes("manifest.json", payload, _cdn_cache.NO_CACHE)
    return len(files)


# --- live transport ----------------------------------------------------------


def _quote(key: str) -> str:
    return urllib.parse.quote(key, safe="/-._~")


def _retrying(what: str, fn: object) -> object:
    """Run ``fn`` with three attempts on transient network failures.

    A promotion HEAD/GET fleet crosses the public internet a few thousand
    times per tag; one dropped connection must not red the release (found
    live 2027-01-02: a read timeout on a prod HEAD escaped as a traceback
    out of the worker pool). HTTP 4xx (except 429) is a verdict, not a
    transient — it fails on the first attempt.
    """
    attempts = 3
    for attempt in range(attempts):
        try:
            return fn()  # type: ignore[operator]
        except urllib.error.HTTPError as exc:
            if exc.code != 429 and exc.code < 500:
                raise
            last: BaseException = exc
        except (
            urllib.error.URLError,
            TimeoutError,
            OSError,
            http.client.IncompleteRead,
        ) as exc:
            last = exc
        if attempt + 1 < attempts:
            time.sleep(2**attempt)
    raise PromotionError(f"{what}: failed after {attempts} attempts: {last}")


class LiveTransport:
    """Public-HTTPS dev reads; boto3 prod writes with the promotion keys."""

    def __init__(
        self,
        dev_base: str,
        prod_base: str,
        prod_client: object | None,
    ) -> None:
        self._dev_base = dev_base.rstrip("/")
        self._prod_base = prod_base.rstrip("/")
        self._prod = prod_client

    def _dev_url(self, key: str) -> str:
        return f"{self._dev_base}/{_quote(key)}"

    def _get_stream(self, url: str) -> BinaryIO:
        request = urllib.request.Request(url, method="GET")
        try:
            return _retrying(
                f"GET {url}",
                lambda: urllib.request.urlopen(request, timeout=120),
            )  # type: ignore[return-value]
        except urllib.error.HTTPError as exc:
            raise PromotionError(f"GET {url}: HTTP {exc.code}") from exc

    def _read_bounded(self, stream: BinaryIO, what: str) -> bytes:
        payload = stream.read(MAX_MANIFEST_BYTES + 1)
        if len(payload) > MAX_MANIFEST_BYTES:
            raise PromotionError(f"{what}: exceeds {MAX_MANIFEST_BYTES} bytes")
        return payload

    def dev_get_bytes(self, key: str) -> bytes:
        with self._get_stream(self._dev_url(key)) as stream:
            return self._read_bounded(stream, f"GET {key}")

    def _head_size(self, url: str) -> int | None:
        def once() -> int | None:
            request = urllib.request.Request(url, method="HEAD")
            try:
                with urllib.request.urlopen(request, timeout=60) as response:
                    length = response.headers.get("Content-Length")
                    return int(length) if length is not None else None
            except urllib.error.HTTPError as exc:
                if exc.code == 404:
                    return None
                raise

        try:
            return _retrying(f"HEAD {url}", once)  # type: ignore[return-value]
        except urllib.error.HTTPError as exc:
            raise PromotionError(f"HEAD {url}: HTTP {exc.code}") from exc

    def dev_head(self, key: str) -> int | None:
        return self._head_size(self._dev_url(key))

    def dev_hash(self, key: str) -> str:
        def once() -> str:
            hasher = hashlib.sha256()
            with self._get_stream(self._dev_url(key)) as stream:
                while chunk := stream.read(DOWNLOAD_CHUNK):
                    hasher.update(chunk)
            return hasher.hexdigest()

        try:
            return _retrying(f"hash {key}", once)  # type: ignore[return-value]
        except (TimeoutError, OSError) as exc:
            raise PromotionError(f"hash {key}: {exc}") from exc

    def _require_prod(self) -> object:
        if self._prod is None:
            raise PromotionError(
                "production client is not configured "
                "(CDN_PROD_ACCESS_KEY_ID / CDN_PROD_SECRET_ACCESS_KEY)"
            )
        return self._prod

    def prod_head(self, key: str) -> int | None:
        if self._prod is None:
            return self._head_size(f"{self._prod_base}/{_quote(key)}")
        from botocore.exceptions import ClientError

        try:
            head = self._prod.head_object(Bucket=PROD_BUCKET, Key=key)  # type: ignore[attr-defined]
        except ClientError as exc:
            if exc.response.get("Error", {}).get("Code") in ("404", "NoSuchKey"):
                return None
            raise PromotionError(f"prod HEAD {key}: {exc}") from exc
        length = head.get("ContentLength")
        return int(length) if isinstance(length, int) else None

    def prod_get(self, key: str) -> bytes:
        prod = self._require_prod()
        from botocore.exceptions import ClientError

        try:
            response = prod.get_object(Bucket=PROD_BUCKET, Key=key)  # type: ignore[attr-defined]
        except ClientError as exc:
            code = exc.response.get("Error", {}).get("Code")
            raise PromotionError(f"prod GET {key}: {code}") from exc
        with response["Body"] as body:
            return self._read_bounded(body, f"prod GET {key}")

    def prod_hash(self, key: str) -> str:
        def once_public() -> str:
            hasher = hashlib.sha256()
            with self._get_stream(f"{self._prod_base}/{_quote(key)}") as stream:
                while chunk := stream.read(DOWNLOAD_CHUNK):
                    hasher.update(chunk)
            return hasher.hexdigest()

        if self._prod is None:
            return once_public()
        prod = self._prod

        def once_boto() -> str:
            hasher = hashlib.sha256()
            response = prod.get_object(Bucket=PROD_BUCKET, Key=key)  # type: ignore[attr-defined]
            with response["Body"] as body:
                while chunk := body.read(DOWNLOAD_CHUNK):
                    hasher.update(chunk)
            return hasher.hexdigest()

        return _retrying(f"prod hash {key}", once_boto)  # type: ignore[return-value]

    def copy_to_prod(self, key: str, cache_control: str) -> None:
        prod = self._require_prod()
        with self._get_stream(self._dev_url(key)) as stream:
            prod.upload_fileobj(  # type: ignore[attr-defined]
                Fileobj=stream,
                Bucket=PROD_BUCKET,
                Key=key,
                ExtraArgs={
                    "CacheControl": cache_control,
                    "ContentType": _cdn_s3.content_type_for(Path(key)),
                },
            )

    def prod_put_bytes(self, key: str, data: bytes, cache_control: str) -> None:
        prod = self._require_prod()
        prod.upload_fileobj(  # type: ignore[attr-defined]
            Fileobj=BytesIO(data),
            Bucket=PROD_BUCKET,
            Key=key,
            ExtraArgs={
                "CacheControl": cache_control,
                "ContentType": _cdn_s3.content_type_for(Path(key)),
            },
        )


def make_prod_client() -> object:
    access = _env("CDN_PROD_ACCESS_KEY_ID")
    secret = _env("CDN_PROD_SECRET_ACCESS_KEY")
    if not access or not secret:
        raise PromotionError(
            "CDN_PROD_ACCESS_KEY_ID / CDN_PROD_SECRET_ACCESS_KEY are empty: "
            "the promotion secrets are not configured in this environment"
        )
    import boto3
    from botocore.client import Config as BotoConfig

    session = boto3.Session(aws_access_key_id=access, aws_secret_access_key=secret)
    return session.client(
        "s3",
        endpoint_url=S3_ENDPOINT,
        config=BotoConfig(
            signature_version="s3v4",
            s3={"addressing_style": "virtual"},
            retries={"max_attempts": 5, "mode": "standard"},
        ),
    )


# --- CLI ---------------------------------------------------------------------


def _load_json(raw: bytes, origin: str) -> object:
    try:
        return json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise PromotionError(f"{origin} is not valid JSON: {exc}") from exc


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = parser.add_mutually_exclusive_group()
    group.add_argument(
        "--apply",
        action="store_true",
        help="verify, copy to prod, archive, publish manifest last",
    )
    group.add_argument(
        "--rollback",
        metavar="TAG",
        help="republish manifests/<TAG>.json as manifest.json",
    )
    parser.add_argument("--tag", help="release tag (required with --apply)")
    parser.add_argument(
        "--dry-run", action="store_true", help="rollback only: verify without writing"
    )
    parser.add_argument(
        "--dev-base-url", default=_env("ORIGA_CDN_DEV_BASE_URL") or DEV_BASE_URL
    )
    parser.add_argument(
        "--prod-base-url", default=_env("ORIGA_CDN_BASE_URL") or PROD_BASE_URL
    )
    parser.add_argument(
        "--repo-root", type=Path, default=Path(__file__).resolve().parent.parent
    )
    args = parser.parse_args(argv)

    try:
        if args.rollback:
            transport = LiveTransport(
                args.dev_base_url, args.prod_base_url, make_prod_client()
            )
            count = apply_rollback(transport, args.rollback, args.dry_run)
            verb = "would restore" if args.dry_run else "restored"
            print(f"rollback {args.rollback}: {verb} manifest.json ({count} keys)")
            return 0

        if args.apply and not args.tag:
            parser.error("--apply requires --tag")

        transport = LiveTransport(
            args.dev_base_url,
            args.prod_base_url,
            make_prod_client() if args.apply else None,
        )
        client_manifest = _load_json(
            transport.dev_get_bytes("manifest.json"), "dev manifest.json"
        )
        sync_manifest = _load_json(
            transport.dev_get_bytes("sync-manifest.json"), "dev sync-manifest.json"
        )
        registry = args.repo_root / "docs" / "media" / "store-assets.json"
        media_assets = assets_from_registry(read_registry(registry))
        items, client_files = build_items(client_manifest, sync_manifest, media_assets)

        if args.apply:
            summary = apply_promotion(transport, items, client_files, args.tag)
            print(
                f"promoted {args.tag}: verified={summary['verified']} "
                f"copied={summary['copied']} manifest_keys={summary['manifest_keys']}"
            )
            return 0

        failures = verify_items(transport, items)
        if failures:
            for line in failures[:20]:
                print(f"FAIL {line}", file=sys.stderr)
            print(f"verification failed: {len(failures)} item(s)", file=sys.stderr)
            return 1
        copies = plan_copies(transport, items)
        print(
            f"verify ok: {len(items)} items, {len(copies)} would copy "
            f"({len(client_files)} client manifest keys)"
        )
        return 0
    except PromotionError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
