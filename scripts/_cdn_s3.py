"""S3 transport for ``deploy_cdn.py`` and ``refresh_cache_control.py``.

Two transports live here because T3 Storage breaks one of them:

- **aws CLI** (shelled out via ``pwsh`` on Windows — how the operator's
  PowerShell environment resolves the AWS wrapper): list-objects, head-object,
  copy-object (Cache-Control refresh), and manifest download. These are reads
  or server-side metadata copies; none uploads a request body, so T3's
  ~24KB single-PUT limit never applies.
- **boto3 multipart upload**: ``upload_file`` / ``sync_directory``. The aws
  CLI only auto-multiparts above its 8MB threshold, so files in the 24KB–8MB
  band (web fonts, audio, JSON) failed as a single PUT. boto3 with a 16KB
  ``TransferConfig`` threshold forces multipart and succeeds.

Centralising both keeps ``deploy_cdn.py`` and ``refresh_cache_control.py``
orchestrators rather than a transport layer.
"""

from __future__ import annotations

import hashlib
import json
import mimetypes
import os
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple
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
from _cdn_s3_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    head_object,  # noqa: F401
    list_remote_objects,  # noqa: F401
    sync_directory,  # noqa: F401
)
from _cdn_s3_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _UNSAFE_KEY_CHARS,  # noqa: F401
    is_safe_key,  # noqa: F401
    filter_safe_keys,  # noqa: F401
    list_keys,  # noqa: F401
    stat_object,  # noqa: F401
)


if TYPE_CHECKING:
    from boto3.s3.transfer import TransferConfig
    from botocore.client import BaseClient

# The main CDN bucket. `origa-content` (account of 2026-12-30) serves
# `s3.origa.jp`; the lost-account bucket `origa` keeps serving the old name
# `s3.origa.uwuwu.net` through CloudFront and is reached with the explicit
# override ``ORIGA_CDN_BUCKET=origa`` and the old keys.
DOWNLOAD_CHUNK_SIZE = 64 * 1024

# copy-object caps at 5 GiB; surfaced so callers can skip oversize objects with
# a clear message instead of an opaque T3 error mid-walk.
COPY_OBJECT_MAX_BYTES = 5 * 1024 * 1024 * 1024

# The aws CLI is invoked through ``pwsh -Command`` (see run_aws_raw), which
# re-parses argv as a PowerShell script. A key containing a PowerShell
# metacharacter could therefore execute as a command/statement rather than a
# literal argument. This is a DENYLIST, not an ASCII allowlist: CJK and other
# Unicode letters are not command separators and pass through safely, which
# matters because kanji_animations/ uses the kanji themselves as filenames
# (一.svg, 丁.svg, ...).


def download_object(key: str, target: Path) -> str:
    """Stream one S3 object to ``target`` and return its SHA256 hex digest.

    ``target`` must be a fresh temporary path: the caller compares the digest
    and decides whether to replace a local file, so a partial download can
    never overwrite a good copy. Uses the same credential contract as the
    upload path (env keys over the ``[origa-t3]`` profile).
    """
    response = _s3_upload_client().get_object(Bucket=S3_BUCKET, Key=key)
    hasher = hashlib.sha256()
    with target.open("wb") as output, response["Body"] as body:
        while chunk := body.read(DOWNLOAD_CHUNK_SIZE):
            hasher.update(chunk)
            output.write(chunk)
    return hasher.hexdigest()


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
        S3_BUCKET,
        "--key",
        key,
        "--copy-source",
        f"{S3_BUCKET}/{key}",
        "--profile",
        S3_PROFILE,
        "--endpoint-url",
        S3_ENDPOINT,
        "--metadata-directive",
        "REPLACE",
        "--cache-control",
        target_cc,
    ]
    if dry_run:
        return True
    result = run_aws_raw(args)
    if result.returncode != 0:
        print(f"  ERROR: copy-object failed for {key}", file=sys.stderr)
        print(result.stderr, file=sys.stderr)
        return False
    return True


# Tigris (T3 Storage) single-PUT body limit ~24KB. Files above this must
# use multipart upload. 16KB threshold/chunk size verified to pass.

# Explicit pins for extensions whose canonical type matters and that mimetypes
# either cannot guess (woff/woff2) or resolves inconsistently across minimal
# installs (.json, .exe — the Windows installer must never be served as
# text/plain by a mis-guessing runner image).


# Reasons a sync-plan entry is scheduled for upload (uwuwu #423 gate).
