"""Apply the dev bucket configuration from ``infra/tigris-dev/`` (uwuwu #3578).

Bucket-level configuration (CORS, public-read policy) needs an admin key
for the bucket; the object-scoped agent keys answer 403 to both calls,
which this script reports as the expected refusal rather than a traceback.
``--probe`` is the credential-free live check from ``infra/tigris-dev/README.md``
(anonymous GET, CORS preflight, ranged GET) and runs after every apply and
every bucket migration.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Final

DEV_BUCKET: Final = "dev-origa-content"
DEV_BASE_URL: Final = "https://dev-origa-content.t3.tigrisbucket.io"
S3_ENDPOINT: Final = "https://t3.storage.dev"
CONFIG_DIR: Final = Path(__file__).resolve().parent.parent / "infra" / "tigris-dev"


def _env(name: str) -> str:
    # ADR-024: an empty env value counts as unset.
    return os.environ.get(name) or ""


def load_configs(config_dir: Path = CONFIG_DIR) -> tuple[dict, dict]:
    cors = json.loads((config_dir / "cors.json").read_text(encoding="utf-8"))
    policy = json.loads(
        (config_dir / "public-read-policy.json").read_text(encoding="utf-8")
    )
    return cors, policy


def apply_config(client: object, bucket: str, cors: dict, policy: dict) -> None:
    """Put CORS + public-read policy; translate the admin refusal."""
    calls = (
        (
            "PutBucketCors",
            lambda: client.put_bucket_cors(Bucket=bucket, CORSConfiguration=cors),
        ),  # type: ignore[attr-defined]
        (
            "PutBucketPolicy",
            lambda: client.put_bucket_policy(  # type: ignore[attr-defined]
                Bucket=bucket, Policy=json.dumps(policy)
            ),
        ),
    )
    for name, call in calls:
        try:
            call()
        except Exception as exc:  # botocore ClientError without importing it here
            code = getattr(exc, "response", {}).get("Error", {}).get("Code", "")
            if code in ("AccessDenied", "403"):
                raise SystemExit(
                    f"{name} refused (403 AccessDenied): bucket configuration "
                    "needs an admin key for the dev bucket — the object-scoped "
                    "agent keys cannot apply it (expected; see "
                    "infra/tigris-dev/README.md)"
                ) from exc
            raise SystemExit(f"{name} failed: {exc}") from exc
    print(f"applied CORS + public-read policy to {bucket}")


def probe(base_url: str) -> int:
    """Anonymous GET + preflight + range probe. Returns the problem count."""
    problems: list[str] = []
    base = base_url.rstrip("/")

    def request(url: str, method: str, headers: dict[str, str]) -> object:
        req = urllib.request.Request(url, method=method, headers=headers)
        try:
            return urllib.request.urlopen(req, timeout=30)
        except (urllib.error.HTTPError, urllib.error.URLError) as exc:
            problems.append(f"{method} {url}: {exc}")
            return None

    response = request(
        f"{base}/manifest.json", "GET", {"Origin": "https://example.com"}
    )
    if response is not None:
        headers = response.headers
        if headers.get("Access-Control-Allow-Origin") != "*":
            problems.append("GET: Access-Control-Allow-Origin is not '*'")
        response.close()

    preflight = request(
        f"{base}/manifest.json",
        "OPTIONS",
        {
            "Origin": "https://example.com",
            "Access-Control-Request-Method": "GET",
        },
    )
    if preflight is not None:
        if preflight.headers.get("Access-Control-Allow-Origin") != "*":
            problems.append("OPTIONS preflight: no Access-Control-Allow-Origin")
        preflight.close()

    ranged = request(f"{base}/manifest.json", "GET", {"Range": "bytes=0-10"})
    if ranged is not None:
        if getattr(ranged, "status", 200) not in (200, 206):
            problems.append(f"ranged GET: HTTP {ranged.status}")
        ranged.close()

    for problem in problems:
        print(f"FAIL {problem}", file=sys.stderr)
    if not problems:
        print(f"probe ok: {base} serves manifest.json with CORS + range")
    return len(problems)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bucket", default=DEV_BUCKET)
    parser.add_argument(
        "--dry-run", action="store_true", help="print the payloads, call nothing"
    )
    parser.add_argument(
        "--probe", action="store_true", help="credential-free live probe only"
    )
    parser.add_argument(
        "--base-url", default=_env("ORIGA_CDN_DEV_BASE_URL") or DEV_BASE_URL
    )
    args = parser.parse_args(argv)

    if args.probe:
        return 1 if probe(args.base_url) else 0

    cors, policy = load_configs()
    if args.dry_run:
        print(json.dumps({"CORS": cors, "Policy": policy}, indent=2))
        print("dry run: nothing applied")
        return 0

    if not _env("AWS_ACCESS_KEY_ID") or not _env("AWS_SECRET_ACCESS_KEY"):
        print(
            "ERROR: bucket-admin credentials are required "
            "(AWS_ACCESS_KEY_ID/AWS_SECRET_ACCESS_KEY); the object-scoped "
            "agent keys cannot apply bucket configuration",
            file=sys.stderr,
        )
        return 1

    import boto3
    from botocore.client import Config as BotoConfig

    client = boto3.Session().client(
        "s3",
        endpoint_url=S3_ENDPOINT,
        config=BotoConfig(
            signature_version="s3v4",
            s3={"addressing_style": "virtual"},
            retries={"max_attempts": 3, "mode": "standard"},
        ),
    )
    apply_config(client, args.bucket, cors, policy)
    return 0


if __name__ == "__main__":
    sys.exit(main())
