"""Access to the CDN bucket: endpoints, credentials and primitives.

The bucket, profile and endpoint every other _cdn_s3_* module works
against; one aws CLI invocation and one boto3 client; the key safety
rule and the content types. Remote reads live in _cdn_s3_objects, the
upload and the sync plans in _cdn_s3_sync.
"""

from __future__ import annotations

from pathlib import Path
import mimetypes
import os
import shutil
import subprocess
import sys
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from boto3.s3.transfer import TransferConfig
    from botocore.client import BaseClient


# The main CDN bucket. `origa-content` (account of 2026-12-30) serves
# `s3.origa.jp`; the lost-account bucket `origa` keeps serving the old name
# `s3.origa.uwuwu.net` through CloudFront and is reached with the explicit
# override ``ORIGA_CDN_BUCKET=origa`` and the old keys.
S3_BUCKET = os.environ.get("ORIGA_CDN_BUCKET", "origa-content") or "origa-content"


S3_PROFILE = "origa-t3"


S3_ENDPOINT = "https://t3.storage.dev"


# copy-object caps at 5 GiB; surfaced so callers can skip oversize objects with
COPY_OBJECT_MAX_BYTES = 5 * 1024 * 1024 * 1024


# The aws CLI is invoked through ``pwsh -Command`` (see run_aws_raw), which
# re-parses argv as a PowerShell script. A key containing a PowerShell
# metacharacter could therefore execute as a command/statement rather than a
# literal argument. This is a DENYLIST, not an ASCII allowlist: CJK and other
# Unicode letters are not command separators and pass through safely, which
# matters because kanji_animations/ uses the kanji themselves as filenames
# (一.svg, 丁.svg, ...).
_UNSAFE_KEY_CHARS = frozenset(" \t\r\n;|&`$\"'<>()@\\")


def s3_uri(key: str) -> str:
    return f"s3://{S3_BUCKET}/{key}"


def run_aws_raw(args: list[str]) -> subprocess.CompletedProcess[str]:
    # On the operator's Windows box the aws CLI is reached through
    # ``pwsh -Command``. On Linux/CI there is no pwsh wrapper — invoke the
    # aws CLI directly (no PowerShell argv reparsing to worry about).
    if shutil.which("pwsh"):
        cmd = ["pwsh", "-Command", "aws", *args]
    else:
        cmd = ["aws", *args]
    try:
        # check=False by design: callers branch on `.returncode`
        # (404 vs other failures) before reporting errors.
        return subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            check=False,
        )
    except FileNotFoundError:
        print("ERROR: 'aws' CLI not found.", file=sys.stderr)
        sys.exit(1)


def _aws_cli_available() -> bool:
    """True when the pwsh+aws CLI pair this script shells out to exists."""
    return shutil.which("pwsh") is not None and shutil.which("aws") is not None


def is_safe_key(key: str) -> bool:
    return bool(key) and not any(ch in _UNSAFE_KEY_CHARS for ch in key)


def filter_safe_keys(keys: list[str]) -> tuple[list[str], list[str]]:
    safe = [k for k in keys if is_safe_key(k)]
    unsafe = [k for k in keys if not is_safe_key(k)]
    return safe, unsafe


# Tigris (T3 Storage) single-PUT body limit ~24KB. Files above this must
# use multipart upload. 16KB threshold/chunk size verified to pass.
MULTIPART_THRESHOLD_BYTES = (
    8 * 1024 * 1024
)  # single-PUT verified on t3.storage.dev (200KB/2MB probes, 2026-09-19); the legacy 24KB single-PUT limit of t3.storageapi.dev is gone


# Explicit pins for extensions whose canonical type matters and that mimetypes
# either cannot guess (woff/woff2) or resolves inconsistently across minimal
# installs (.json, .exe — the Windows installer must never be served as
# text/plain by a mis-guessing runner image).
_CONTENT_TYPE_OVERRIDES: dict[str, str] = {
    ".woff2": "font/woff2",
    ".woff": "font/woff",
    ".json": "application/json",
    ".exe": "application/octet-stream",
}


_s3_client: BaseClient | None = None


_transfer_configs: dict[int, "TransferConfig"] = {}


def _s3_upload_client() -> BaseClient:
    """Return the shared boto3 S3 client used by every upload path.

    Credential-source contract: explicit environment credentials
    (``AWS_ACCESS_KEY_ID`` set) take precedence over the local ``[origa-t3]``
    profile for ALL scripts built on this transport (``deploy_cdn.py``).
    CI exports scoped keys through the environment; operator machines keep
    the profile in ~/.aws/credentials and export nothing, so each side gets
    the credentials it owns. Exporting env credentials on an operator machine
    deliberately overrides the profile — useful for testing, but be aware the
    deploy then runs as that principal.

    boto3 stays imported lazily so refresh_cache_control.py — which only uses
    the aws-CLI helpers and never uploads — does not require boto3 to be
    installed just to import _cdn_s3.
    """
    global _s3_client
    if _s3_client is None:
        try:
            import boto3
        except ModuleNotFoundError:
            print(
                "ERROR: boto3 is not installed; run `uv sync` in scripts/.",
                file=sys.stderr,
            )
            sys.exit(1)
        from botocore.client import Config as BotoConfig

        if os.environ.get("AWS_ACCESS_KEY_ID"):
            session = boto3.Session()
        else:
            session = boto3.Session(profile_name=S3_PROFILE)
        _s3_client = session.client(
            "s3",
            endpoint_url=S3_ENDPOINT,
            config=BotoConfig(
                signature_version="s3v4",
                s3={"addressing_style": "virtual"},
                retries={"max_attempts": 5, "mode": "standard"},
            ),
        )
    return _s3_client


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
