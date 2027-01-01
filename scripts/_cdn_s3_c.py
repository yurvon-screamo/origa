"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
import mimetypes
import sys
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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
from _cdn_s3_c_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    MULTIPART_THRESHOLD_BYTES,
    _CONTENT_TYPE_OVERRIDES,
    _transfer_configs,
    _transfer_config,
    content_type_for,
    _upload_via_boto3,
    upload_file,
)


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
        S3_BUCKET,
        "--profile",
        S3_PROFILE,
        "--endpoint-url",
        S3_ENDPOINT,
    ]
    if prefix:
        args += ["--prefix", prefix]
    if token:
        args += ["--continuation-token", token]
    result = run_aws_raw(args)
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







