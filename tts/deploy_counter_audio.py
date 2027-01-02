#!/usr/bin/env python3
"""Upload only the rewritten counter-suffix clips under ``counters/audio/``.

The deploy used for uwuwu#2035 is kept here so the recipe in ``tts/README.md``
is runnable from a checkout. It never touches the CDN manifest, never overwrites
a v1 key, and refuses a partial or mismatched corpus. The bucket and the
credential route follow the shared CDN transport contract (uwuwu #3578):
dev bucket by default, env credentials from the uwuwu secrets win, and a
profile is only the explicit ``ORIGA_CDN_PROFILE`` laptop fallback.

    python3 tts/deploy_counter_audio.py \
        --manifest out/final/manifest.json --opus-dir opus-final --dry-run
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PREFIX = "counters/audio/"
CACHE_CONTROL = "public, max-age=31536000, immutable"
ENDPOINT = "https://t3.storage.dev"
DEV_BUCKET = "dev-origa-content"
PROD_BUCKET = "origa-content"
EXPECTED_CLIPS = 840


def _env(name: str) -> str:
    # ADR-024: an empty env value counts as unset.
    return os.environ.get(name) or ""


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--opus-dir", required=True, type=Path)
    parser.add_argument("--profile", default=None,
                        help="AWS profile (default: ORIGA_CDN_PROFILE env)")
    parser.add_argument("--endpoint", default=ENDPOINT)
    parser.add_argument(
        "--bucket",
        default=_env("ORIGA_CDN_BUCKET") or DEV_BUCKET,
        help=f"target bucket (default: ORIGA_CDN_BUCKET or {DEV_BUCKET})",
    )
    parser.add_argument("--expect", type=int, default=EXPECTED_CLIPS)
    parser.add_argument("--dry-run", action="store_true")
    return parser.parse_args()


def guard_prod(bucket: str) -> None:
    """A prod write needs ORIGA_CDN_TARGET=prod plus ORIGA_CDN_PROD_OK=1."""
    if bucket != PROD_BUCKET:
        return
    if _env("ORIGA_CDN_TARGET") == "prod" and _env("ORIGA_CDN_PROD_OK") == "1":
        print(
            f"WARNING: writing to the PRODUCTION bucket {PROD_BUCKET} "
            "(explicit ORIGA_CDN_TARGET=prod)",
            file=sys.stderr,
        )
        return
    raise SystemExit(
        f"refusing upload to production bucket {PROD_BUCKET}: agents write "
        "to dev by default; a deliberate prod write requires "
        "ORIGA_CDN_TARGET=prod and ORIGA_CDN_PROD_OK=1"
    )


def load_corpus(manifest_path: Path, opus_dir: Path, expect: int) -> dict[str, bytes]:
    """Read the encoded bytes; a missing, duplicate or altered opus is fatal."""
    rows = json.loads(manifest_path.read_text(encoding="utf-8"))
    keys = [str(row["id"]) for row in rows]
    if len(keys) != expect or len(set(keys)) != expect:
        raise SystemExit(
            f"expected {expect} unique keys, got {len(keys)} / {len(set(keys))}"
        )
    corpus: dict[str, bytes] = {}
    for row in rows:
        key = str(row["id"])
        opus = opus_dir / f"{key}.opus"
        if not opus.is_file():
            raise SystemExit(f"missing opus for {key}: {opus}")
        data = opus.read_bytes()
        if row.get("sha256") and hashlib.sha256(data).hexdigest() != row["sha256"]:
            raise SystemExit(f"manifest sha256 mismatch for {key}")
        corpus[key] = data
    return corpus


def upload_corpus(args: argparse.Namespace, corpus: dict[str, bytes]) -> None:
    # Imported here so the pure corpus checks run without boto3 in CI.
    import boto3

    profile = args.profile or _env("ORIGA_CDN_PROFILE") or None
    if _env("AWS_ACCESS_KEY_ID"):
        session = boto3.Session()
    elif profile:
        session = boto3.Session(profile_name=profile)
    else:
        raise SystemExit(
            "no CDN credentials route: export AWS_ACCESS_KEY_ID/"
            "AWS_SECRET_ACCESS_KEY from the uwuwu secrets (project origa: "
            "TIGRIS_ACCESS_KEY_ID / TIGRIS_SECRET_ACCESS_KEY, the dev key) "
            "or set ORIGA_CDN_PROFILE=<profile> (owner laptop fallback)"
        )
    client = session.client("s3", endpoint_url=args.endpoint, region_name="auto")

    def upload(item: tuple[str, bytes]) -> str:
        key, data = item
        client.put_object(
            Bucket=args.bucket,
            Key=PREFIX + key + ".opus",
            Body=data,
            CacheControl=CACHE_CONTROL,
        )
        return key

    with ThreadPoolExecutor(max_workers=12) as pool:
        written = list(pool.map(upload, corpus.items()))
    for key in written:
        head = client.head_object(Bucket=args.bucket, Key=PREFIX + key + ".opus")
        if head["CacheControl"] != CACHE_CONTROL:
            raise SystemExit(f"bad Cache-Control for {key}: {head['CacheControl']}")
    print(f"uploaded and verified {len(written)} immutable objects", flush=True)


def main() -> None:
    args = parse_args()
    if not args.dry_run:
        guard_prod(args.bucket)
    corpus = load_corpus(args.manifest, args.opus_dir, args.expect)
    if args.dry_run:
        print(
            f"dry run: {len(corpus)} keys under {PREFIX}, bucket {args.bucket}, "
            f"Cache-Control {CACHE_CONTROL}",
            flush=True,
        )
        return
    upload_corpus(args, corpus)


if __name__ == "__main__":
    main()
