"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import TYPE_CHECKING

S3_BUCKET = os.environ.get("ORIGA_CDN_BUCKET", "origa-content") or "origa-content"

S3_PROFILE = "origa-t3"

S3_ENDPOINT = "https://t3.storage.dev"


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

        if _aws_cli_available():
            result = run_aws_raw(
                [
                    "s3",
                    "cp",
                    s3_uri("manifest.json"),
                    str(tmp_path),
                    "--profile",
                    S3_PROFILE,
                    "--endpoint-url",
                    S3_ENDPOINT,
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
                response = _s3_upload_client().get_object(
                    Bucket=S3_BUCKET, Key="manifest.json"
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


def _aws_cli_available() -> bool:
    """True when the pwsh+aws CLI pair this script shells out to exists."""
    return shutil.which("pwsh") is not None and shutil.which("aws") is not None


if TYPE_CHECKING:
    from botocore.client import BaseClient

_s3_client: BaseClient | None = None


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
