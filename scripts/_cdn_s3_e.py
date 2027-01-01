"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import sys
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _cdn_s3_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    ObjectMetadata,
    RemoteObject,
    SYNC_REASON_NEW_KEY,
    SYNC_REASON_SIZE_DIFFERS,
    SYNC_REASON_SAME_SIZE_NEWER_MTIME,
    SYNC_REASON_FORCE,
    SyncPlanEntry,
    SyncPlan,
    build_sync_plan,
)
from _cdn_s3_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    S3_BUCKET,
    S3_PROFILE,
    S3_ENDPOINT,
    s3_uri,
    run_aws_raw,
    download_remote_manifest,
    _aws_cli_available,
    _s3_client,
    _s3_upload_client,
)
from _cdn_s3_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _list_key_page,
    MULTIPART_THRESHOLD_BYTES,
    _CONTENT_TYPE_OVERRIDES,
    _transfer_configs,
    _transfer_config,
    content_type_for,
    _upload_via_boto3,
    upload_file,
)

_UNSAFE_KEY_CHARS = frozenset(" \t\r\n;|&`$\"'<>()@\\")

def is_safe_key(key: str) -> bool:
    return bool(key) and not any(ch in _UNSAFE_KEY_CHARS for ch in key)

def filter_safe_keys(keys: list[str]) -> tuple[list[str], list[str]]:
    safe = [k for k in keys if is_safe_key(k)]
    unsafe = [k for k in keys if not is_safe_key(k)]
    return safe, unsafe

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

    safe, unsafe = filter_safe_keys(raw)
    for key in unsafe:
        print(f"  WARNING: dropping unsafe key: {key!r}", file=sys.stderr)
    return safe, len(unsafe)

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

    params: dict[str, object] = {"Bucket": S3_BUCKET, "Key": key}
    if with_checksum:
        params["ChecksumMode"] = "ENABLED"
    try:
        data = _s3_upload_client().head_object(**params)
    except (BotoCoreError, ClientError) as exc:
        print(f"  WARNING: boto3 head-object failed for {key}: {exc}", file=sys.stderr)
        return None
    length = data.get("ContentLength")
    return ObjectMetadata(
        cache_control=data.get("CacheControl"),
        content_length=int(length) if isinstance(length, int) else None,
        checksum_sha256=data.get("ChecksumSHA256"),
    )
