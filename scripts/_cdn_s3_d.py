"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
import sys
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _cdn_s3_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    ObjectMetadata,  # noqa: F401
    RemoteObject,  # noqa: F401
    SYNC_REASON_NEW_KEY,  # noqa: F401
    SYNC_REASON_SIZE_DIFFERS,  # noqa: F401
    SYNC_REASON_SAME_SIZE_NEWER_MTIME,  # noqa: F401
    SYNC_REASON_FORCE,  # noqa: F401
    SyncPlanEntry,  # noqa: F401
    SyncPlan,  # noqa: F401
    build_sync_plan,  # noqa: F401
)
from _cdn_s3_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    S3_BUCKET,  # noqa: F401
    S3_PROFILE,  # noqa: F401
    S3_ENDPOINT,  # noqa: F401
    s3_uri,  # noqa: F401
    run_aws_raw,  # noqa: F401
    download_remote_manifest,  # noqa: F401
    _aws_cli_available,  # noqa: F401
    _s3_client,  # noqa: F401
    _s3_upload_client,  # noqa: F401
)
from _cdn_s3_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _list_key_page,  # noqa: F401
    MULTIPART_THRESHOLD_BYTES,  # noqa: F401
    _CONTENT_TYPE_OVERRIDES,  # noqa: F401
    _transfer_configs,  # noqa: F401
    _transfer_config,  # noqa: F401
    content_type_for,  # noqa: F401
    _upload_via_boto3,  # noqa: F401
    upload_file,  # noqa: F401
)
from _cdn_s3_d_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    list_remote_objects,  # noqa: F401
    sync_directory,  # noqa: F401
)


def head_object(key: str) -> ObjectMetadata | None:
    result = run_aws_raw(
        [
            "s3api",
            "head-object",
            "--bucket",
            S3_BUCKET,
            "--key",
            key,
            "--profile",
            S3_PROFILE,
            "--endpoint-url",
            S3_ENDPOINT,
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
