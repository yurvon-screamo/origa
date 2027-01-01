"""Part of _cdn_s3_c.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import mimetypes
import sys
from pathlib import Path

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from boto3.s3.transfer import TransferConfig
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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

MULTIPART_THRESHOLD_BYTES = (
    8 * 1024 * 1024
)  # single-PUT verified on t3.storage.dev (200KB/2MB probes, 2026-09-19); the legacy 24KB single-PUT limit of t3.storageapi.dev is gone

_CONTENT_TYPE_OVERRIDES: dict[str, str] = {
    ".woff2": "font/woff2",
    ".woff": "font/woff",
    ".json": "application/json",
    ".exe": "application/octet-stream",
}

_transfer_configs: dict[int, "TransferConfig"] = {}


def _transfer_config(chunk_size: int = MULTIPART_THRESHOLD_BYTES) -> TransferConfig:
    """Multipart TransferConfig for ``chunk_size``, cached per size.

    The default 16KB threshold/chunk forces multipart for the small files
    T3's ~24KB single-PUT limit would reject. Large binaries (the ~58MB
    release installer) pass a bigger chunk so one key is ~7 parts instead
    of ~3.5k sequential PUTs — 8MB parts are proven on T3 (the aws CLI
    historically auto-multiparted above its own 8MB threshold). Configs are
    cached per chunk_size so repeated uploads reuse one object.
    """
    config = _transfer_configs.get(chunk_size)
    if config is None:
        from boto3.s3.transfer import TransferConfig

        config = TransferConfig(
            multipart_threshold=chunk_size,
            multipart_chunksize=chunk_size,
            # 157k+ small files (kanji SVGs) upload serially at ~5 files/s,
            # which is an 8+ hour deploy; 32 parallel PUTs cut it further.
            # Raise back down if the S3 endpoint starts throttling (429).
            max_concurrency=32,
        )
        _transfer_configs[chunk_size] = config
    return config


def content_type_for(path: Path) -> str:
    override = _CONTENT_TYPE_OVERRIDES.get(path.suffix.lower())
    if override:
        return override
    guessed, _ = mimetypes.guess_type(str(path))
    return guessed or "application/octet-stream"


def _upload_via_boto3(
    local_path: Path, key: str, extra_args: dict[str, str], chunk_size: int
) -> None:
    _s3_upload_client().upload_file(
        Filename=str(local_path),
        Bucket=S3_BUCKET,
        Key=key,
        ExtraArgs=extra_args,
        Config=_transfer_config(chunk_size),
    )


def upload_file(
    local_path: Path,
    key: str,
    cache_control: str,
    dry_run: bool,
    *,
    chunk_size: int = MULTIPART_THRESHOLD_BYTES,
    checksum_algorithm: str | None = None,
) -> None:
    """Upload one file to S3 via boto3 with a forced-low multipart threshold.

    A fresh PUT carries CacheControl/ContentType through ExtraArgs directly, so
    no separate metadata copy is needed. The 16KB threshold makes any body
    larger than that upload as multipart parts, sidestepping T3 Storage's
    single-PUT limit that breaks the aws CLI for 24KB-8MB files. boto3 errors
    abort the deploy with the offending key rather than a raw traceback.

    ``chunk_size`` overrides the multipart threshold/chunk (see
    :func:`_transfer_config`). ``checksum_algorithm`` (e.g. ``"SHA256"``)
    requests a stored checksum; S3-compatible stores that reject the checksum
    extension fail the upload — in that case it is retried once WITHOUT the
    checksum (a wide catch is deliberate: a non-checksum failure simply fails
    the retry identically) and integrity then rests on the caller's GET-side
    verification.
    """
    size = local_path.stat().st_size
    content_type = content_type_for(local_path)
    if dry_run:
        print(
            f"  [DRY-RUN] boto3 upload {local_path.name} -> {s3_uri(key)} "
            f"({size} B) [CacheControl={cache_control}, "
            f"ContentType={content_type}]"
        )
        return
    from boto3.exceptions import S3UploadFailedError as Boto3S3UploadFailedError
    from botocore.exceptions import BotoCoreError, ClientError
    from s3transfer.exceptions import RetriesExceededError, S3UploadFailedError

    # boto3 wraps transfer failures in its OWN S3UploadFailedError
    # (boto3.exceptions), distinct from s3transfer's class of the same name —
    # catching only the s3transfer flavor lets real upload failures escape
    # as raw tracebacks (seen live: UploadPart InternalError on T3).
    upload_errors = (
        BotoCoreError,
        ClientError,
        RetriesExceededError,
        S3UploadFailedError,
        Boto3S3UploadFailedError,
    )
    extra_args: dict[str, str] = {
        "CacheControl": cache_control,
        "ContentType": content_type,
    }
    if checksum_algorithm is not None:
        extra_args["ChecksumAlgorithm"] = checksum_algorithm
    try:
        _upload_via_boto3(local_path, key, extra_args, chunk_size)
    except upload_errors as exc:
        if checksum_algorithm is None:
            print(f"ERROR: boto3 upload failed for {key}: {exc}", file=sys.stderr)
            sys.exit(1)
        print(
            f"WARNING: checksum-enabled upload failed for {key} ({exc}); "
            "retrying without checksum",
            file=sys.stderr,
        )
        retry_args = {
            name: value
            for name, value in extra_args.items()
            if name != "ChecksumAlgorithm"
        }
        try:
            _upload_via_boto3(local_path, key, retry_args, chunk_size)
        except upload_errors as retry_exc:
            print(
                f"ERROR: boto3 upload failed for {key}: {retry_exc}",
                file=sys.stderr,
            )
            sys.exit(1)
