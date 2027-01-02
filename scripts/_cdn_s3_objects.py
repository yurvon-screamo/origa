"""Reads of remote CDN objects: listing, metadata, download, cache-control copy.

The inventory side of a deploy: which keys exist with what size and
mtime, the manifest as published, a single object's bytes, and a
server-side copy that rewrites Cache-Control.
"""

from __future__ import annotations

from typing import NamedTuple
from pathlib import Path
from datetime import datetime
import hashlib
import json
import sys
import tempfile

import _cdn_s3


class ObjectMetadata(NamedTuple):
    cache_control: str | None
    content_length: int | None
    checksum_sha256: str | None = None


DOWNLOAD_CHUNK_SIZE = 64 * 1024


class RemoteObject(NamedTuple):
    size: int
    last_modified_epoch: float


def _list_key_page(
    token: str | None, prefix: str | None = None
) -> tuple[list[str], str | None, bool]:
    """Fetch one list-objects-v2 page.

    Returns the page's keys, the continuation token for the next page (None if
    not truncated), and whether more pages remain.
    """
    args = [
        "s3api",
        "list-objects-v2",
        "--bucket",
        _cdn_s3.S3_BUCKET,
        "--profile",
        _cdn_s3.S3_PROFILE,
        "--endpoint-url",
        _cdn_s3.S3_ENDPOINT,
    ]
    if prefix:
        args += ["--prefix", prefix]
    if token:
        args += ["--continuation-token", token]
    result = _cdn_s3.run_aws_raw(args)
    if result.returncode != 0:
        print("ERROR: list-objects-v2 failed", file=sys.stderr)
        print(result.stderr, file=sys.stderr)
        sys.exit(1)

    data = json.loads(result.stdout) if result.stdout.strip() else {}
    keys = [
        obj["Key"]
        for obj in data.get("Contents", [])
        if isinstance(obj.get("Key"), str)
    ]
    return keys, data.get("NextContinuationToken"), bool(data.get("IsTruncated"))


def list_keys(prefix: str | None = None) -> tuple[list[str], int]:
    """List object keys (optionally under ``prefix``), paginating fully.

    Returns the safe keys plus a count of keys dropped as unsafe (shell
    metacharacters). Aborts if S3 signals truncation without a continuation
    token — that would silently lose keys.
    """
    raw: list[str] = []
    token: str | None = None
    while True:
        keys, next_token, truncated = _list_key_page(token, prefix)
        raw.extend(keys)
        if not truncated:
            break
        if not next_token:
            print(
                "ERROR: S3 returned IsTruncated without NextContinuationToken; "
                "cannot paginate safely",
                file=sys.stderr,
            )
            sys.exit(1)
        token = next_token

    safe, unsafe = _cdn_s3.filter_safe_keys(raw)
    for key in unsafe:
        print(f"  WARNING: dropping unsafe key: {key!r}", file=sys.stderr)
    return safe, len(unsafe)


def head_object(key: str) -> ObjectMetadata | None:
    result = _cdn_s3.run_aws_raw(
        [
            "s3api",
            "head-object",
            "--bucket",
            _cdn_s3.S3_BUCKET,
            "--key",
            key,
            "--profile",
            _cdn_s3.S3_PROFILE,
            "--endpoint-url",
            _cdn_s3.S3_ENDPOINT,
        ]
    )
    if result.returncode != 0:
        print(f"  WARNING: head-object failed for {key}", file=sys.stderr)
        print(result.stderr, file=sys.stderr)
        return None
    data = json.loads(result.stdout) if result.stdout.strip() else {}
    length = data.get("ContentLength")
    return ObjectMetadata(
        cache_control=data.get("CacheControl"),
        content_length=int(length) if isinstance(length, int) else None,
    )


def stat_object(key: str, *, with_checksum: bool = False) -> ObjectMetadata | None:
    """HEAD one object via boto3 — unlike :func:`head_object`, no pwsh/aws CLI
    wrapper, so this works on the Linux CI runner.

    ``with_checksum=True`` adds ``ChecksumMode=ENABLED`` so stores that keep
    upload checksums return them; a store that chokes on the mode makes the
    call fail and returns None, leaving the caller free to fall back to a
    plain stat. Returns None (with a printed warning) on any error, mirroring
    :func:`head_object` semantics.
    """
    from botocore.exceptions import BotoCoreError, ClientError

    params: dict[str, object] = {"Bucket": _cdn_s3.S3_BUCKET, "Key": key}
    if with_checksum:
        params["ChecksumMode"] = "ENABLED"
    try:
        data = _cdn_s3._s3_upload_client().head_object(**params)
    except (BotoCoreError, ClientError) as exc:
        print(f"  WARNING: boto3 head-object failed for {key}: {exc}", file=sys.stderr)
        return None
    length = data.get("ContentLength")
    return ObjectMetadata(
        cache_control=data.get("CacheControl"),
        content_length=int(length) if isinstance(length, int) else None,
        checksum_sha256=data.get("ChecksumSHA256"),
    )


def list_remote_objects(prefix: str) -> dict[str, RemoteObject]:
    """Map remote object keys under ``prefix`` to size + last-modified time.

    Paginates list-objects-v2 fully. ``sync_directory`` diffs this against
    local files. Change detection depends on the directory's cache tier:
    release-updated dirs compare size + mtime; truly-static dirs (immutable
    content — audio, models, stroke art, fonts) compare byte size only,
    because a git checkout refreshes local mtimes in bulk and the mtime rule
    would otherwise re-upload 100k+ unchanged files on every deploy (#551).
    """
    client = _cdn_s3._s3_upload_client()
    normalized = prefix if prefix.endswith("/") else prefix + "/"
    objects: dict[str, RemoteObject] = {}
    paginator = client.get_paginator("list_objects_v2")
    for page in paginator.paginate(Bucket=_cdn_s3.S3_BUCKET, Prefix=normalized):
        for obj in page.get("Contents", []):
            obj_key = obj.get("Key")
            if not isinstance(obj_key, str):
                continue
            last_modified = obj.get("LastModified")
            last_modified_epoch = (
                last_modified.timestamp()
                if isinstance(last_modified, datetime)
                else 0.0
            )
            objects[obj_key] = RemoteObject(
                int(obj.get("Size", 0)), last_modified_epoch
            )
    return objects


def download_object(key: str, target: Path) -> str:
    """Stream one S3 object to ``target`` and return its SHA256 hex digest.

    ``target`` must be a fresh temporary path: the caller compares the digest
    and decides whether to replace a local file, so a partial download can
    never overwrite a good copy. Uses the same credential contract as the
    upload path (env keys over the ``[origa-t3]`` profile).
    """
    response = _cdn_s3._s3_upload_client().get_object(Bucket=_cdn_s3.S3_BUCKET, Key=key)
    hasher = hashlib.sha256()
    with target.open("wb") as output, response["Body"] as body:
        while chunk := body.read(DOWNLOAD_CHUNK_SIZE):
            hasher.update(chunk)
            output.write(chunk)
    return hasher.hexdigest()


def download_remote_manifest(dry_run: bool) -> dict[str, object] | None:
    # delete=False because the aws CLI runs as a separate process and re-opens
    # the path by name on Windows; cleanup happens in the ``finally`` below so
    # the temp file cannot leak even on dry-run / error paths.
    with tempfile.NamedTemporaryFile(suffix=".json", delete=False) as tmp:
        tmp_path = Path(tmp.name)

    try:
        if dry_run:
            print("  [DRY-RUN] would download remote manifest")
            return None

        if _cdn_s3._aws_cli_available():
            result = _cdn_s3.run_aws_raw(
                [
                    "s3",
                    "cp",
                    _cdn_s3.s3_uri("manifest.json"),
                    str(tmp_path),
                    "--profile",
                    _cdn_s3.S3_PROFILE,
                    "--endpoint-url",
                    _cdn_s3.S3_ENDPOINT,
                ]
            )

            if result.returncode != 0:
                if "404" in result.stderr or "NoSuchKey" in result.stderr:
                    print("  Remote manifest not found (first deployment)")
                    return None
                print("ERROR: failed to download remote manifest", file=sys.stderr)
                print(result.stderr, file=sys.stderr)
                sys.exit(1)
        else:
            # Linux operators have no pwsh/aws CLI pair — fall back to the
            # same boto3 transport the upload path already uses.
            import botocore.exceptions

            try:
                response = _cdn_s3._s3_upload_client().get_object(
                    Bucket=_cdn_s3.S3_BUCKET, Key="manifest.json"
                )
                tmp_path.write_bytes(response["Body"].read())
            except botocore.exceptions.ClientError as e:
                if e.response.get("Error", {}).get("Code") in ("NoSuchKey", "404"):
                    print("  Remote manifest not found (first deployment)")
                    return None
                print(
                    f"ERROR: failed to download remote manifest: {e}", file=sys.stderr
                )
                sys.exit(1)

        content = tmp_path.read_text(encoding="utf-8")
        return json.loads(content)
    finally:
        tmp_path.unlink(missing_ok=True)


# a clear message instead of an opaque T3 error mid-walk.

# copy-object caps at 5 GiB; surfaced so callers can skip oversize objects with
# a clear message instead of an opaque T3 error mid-walk.
COPY_OBJECT_MAX_BYTES = 5 * 1024 * 1024 * 1024


def copy_object_cache_control(key: str, target_cc: str, dry_run: bool) -> bool:
    """Rewrite one object's Cache-Control via a server-side self-copy.

    Returns True if applied (or previewed in dry-run), False if the copy
    failed — the caller continues with the remaining objects rather than
    aborting the whole walk.
    """
    args = [
        "s3api",
        "copy-object",
        "--bucket",
        _cdn_s3.S3_BUCKET,
        "--key",
        key,
        "--copy-source",
        f"{_cdn_s3.S3_BUCKET}/{key}",
        "--profile",
        _cdn_s3.S3_PROFILE,
        "--endpoint-url",
        _cdn_s3.S3_ENDPOINT,
        "--metadata-directive",
        "REPLACE",
        "--cache-control",
        target_cc,
    ]
    if dry_run:
        return True
    result = _cdn_s3.run_aws_raw(args)
    if result.returncode != 0:
        print(f"  ERROR: copy-object failed for {key}", file=sys.stderr)
        print(result.stderr, file=sys.stderr)
        return False
    return True
