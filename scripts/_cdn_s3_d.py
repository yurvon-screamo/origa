"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
import sys
from datetime import datetime
from pathlib import Path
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
from _cdn_s3_d_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    list_remote_objects,
    sync_directory,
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


