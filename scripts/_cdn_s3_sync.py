"""Upload to the CDN bucket and the plan of a family sync.

upload_file puts one local file (multipart above the threshold); a sync
plan says per key why it would upload (new, size differs, same size but
newer mtime, force), and sync_directory executes a plan under the
family's Cache-Control.
"""

from __future__ import annotations

from typing import NamedTuple
from pathlib import Path
import sys

import _cdn_s3
import _cdn_s3_objects
from _cdn_s3_objects import RemoteObject


# Reasons a sync-plan entry is scheduled for upload (uwuwu #423 gate).
SYNC_REASON_NEW_KEY = "new-key"


SYNC_REASON_SIZE_DIFFERS = "size-differs"


SYNC_REASON_SAME_SIZE_NEWER_MTIME = "same-size-newer-mtime"


SYNC_REASON_FORCE = "force"


class SyncPlanEntry(NamedTuple):
    """One file scheduled for upload by :func:`build_sync_plan`."""

    key: str
    local_path: Path
    reason: str
    local_mtime: float
    size: int


class SyncPlan(NamedTuple):
    """Pure diff result for one sync directory: uploads + skip count."""

    prefix: str
    entries: tuple[SyncPlanEntry, ...]
    skipped: int = 0

    @property
    def keys(self) -> list[str]:
        return [entry.key for entry in self.entries]


def upload_file(
    local_path: Path,
    key: str,
    cache_control: str,
    dry_run: bool,
    *,
    chunk_size: int = _cdn_s3.MULTIPART_THRESHOLD_BYTES,
    checksum_algorithm: str | None = None,
) -> None:
    """Upload one file to S3 via boto3 with a forced-low multipart threshold.

    A fresh PUT carries CacheControl/ContentType through ExtraArgs directly, so
    no separate metadata copy is needed. The 16KB threshold makes any body
    larger than that upload as multipart parts, sidestepping T3 Storage's
    single-PUT limit that breaks the aws CLI for 24KB-8MB files. boto3 errors
    abort the deploy with the offending key rather than a raw traceback.

    ``chunk_size`` overrides the multipart threshold/chunk (see
    :func:`_cdn_s3._transfer_config`). ``checksum_algorithm`` (e.g. ``"SHA256"``)
    requests a stored checksum; S3-compatible stores that reject the checksum
    extension fail the upload — in that case it is retried once WITHOUT the
    checksum (a wide catch is deliberate: a non-checksum failure simply fails
    the retry identically) and integrity then rests on the caller's GET-side
    verification.
    """
    size = local_path.stat().st_size
    content_type = _cdn_s3.content_type_for(local_path)
    if dry_run:
        print(
            f"  [DRY-RUN] boto3 upload {local_path.name} -> {_cdn_s3.s3_uri(key)} "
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
        _cdn_s3._upload_via_boto3(local_path, key, extra_args, chunk_size)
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
            _cdn_s3._upload_via_boto3(local_path, key, retry_args, chunk_size)
        except upload_errors as retry_exc:
            print(
                f"ERROR: boto3 upload failed for {key}: {retry_exc}",
                file=sys.stderr,
            )
            sys.exit(1)


def build_sync_plan(
    local_dir: Path,
    prefix: str,
    remote_objects: dict[str, RemoteObject] | None,
    ignore_mtime: bool = False,
    force: bool = False,
    exclude_prefixes: list[str] | None = None,
) -> SyncPlan:
    """Pure diff of a local sync dir against a remote listing snapshot.

    Mirrors the decision ``sync_directory`` historically made inline: a file
    is scheduled when the remote key is absent, its size differs, or (unless
    ``ignore_mtime``) its local mtime is newer than the remote LastModified.
    ``force`` schedules every file. Each scheduled entry carries the reason
    (``SYNC_REASON_*``) so the deploy gate (uwuwu #423) can summarise and
    scope-check the plan before anything is uploaded.
    """
    base_prefix = prefix.rstrip("/") + "/"
    excludes = tuple(exclude_prefixes or [])
    remote = remote_objects or {}
    entries: list[SyncPlanEntry] = []
    skipped = 0
    for local_path in sorted(local_dir.rglob("*")):
        if not local_path.is_file() or local_path.name == "README.md":
            continue
        rel = local_path.relative_to(local_dir).as_posix()
        if any(rel.startswith(e) for e in excludes):
            continue
        key = base_prefix + rel
        stat_result = local_path.stat()
        info = remote.get(key)
        if force:
            reason = SYNC_REASON_FORCE
        elif info is None:
            reason = SYNC_REASON_NEW_KEY
        elif info.size != stat_result.st_size:
            reason = SYNC_REASON_SIZE_DIFFERS
        elif not ignore_mtime and stat_result.st_mtime > info.last_modified_epoch:
            reason = SYNC_REASON_SAME_SIZE_NEWER_MTIME
        else:
            skipped += 1
            continue
        entries.append(
            SyncPlanEntry(
                key=key,
                local_path=local_path,
                reason=reason,
                local_mtime=stat_result.st_mtime,
                size=stat_result.st_size,
            )
        )
    return SyncPlan(prefix=prefix, entries=tuple(entries), skipped=skipped)


def sync_directory(
    local_dir: Path,
    prefix: str,
    cache_control: str,
    dry_run: bool,
    ignore_mtime: bool = False,
    force: bool = False,
    exclude_prefixes: list[str] | None = None,
    plan: SyncPlan | None = None,
    exclude_keys: frozenset[str] | set[str] | None = None,
) -> None:
    """Upload new/changed local files under ``local_dir`` to a bucket prefix.

    Mirrors ``aws s3 sync``: walk local files recursively, skip README.md, and
    upload only objects that are absent remotely, differ in byte size, or whose
    local mtime is newer than the remote LastModified. Prints an upload
    progress line (done/total, skipped, rate, elapsed) every 500 files
    for each directory.

    ``force`` skips the diff entirely and re-uploads every file — the
    recovery path when a size-only directory (see ``deploy_cdn``) receives a
    same-size content edit that the size comparison cannot see.

    ``ignore_mtime`` drops the mtime comparison and trusts matching byte
    sizes. It is the standing policy for truly-static directories (see
    ``deploy_cdn.SIZE_ONLY_SYNC_DIRS``) and an opt-in for the rest via
    ``--ignore-mtime``: a cdn/ checkout copied *after* the last deploy has
    fresh mtimes for every file, and the mtime rule would otherwise
    re-upload the entire static tree.

    ``plan`` (from :func:`build_sync_plan`) executes a pre-built diff without
    re-listing remote; when ``plan`` is given it takes full precedence and
    ``ignore_mtime``/``force``/``exclude_prefixes`` are ignored (they only
    shape the diff built in the ``plan is None`` branch) — callers must pass
    a plan built with the same options they mean to apply. ``exclude_keys``
    drops keys already uploaded by an
    earlier step (versioned ∩ sync overlap, uwuwu #423) so a stale listing
    snapshot cannot force a duplicate upload.
    """
    if dry_run:
        return
    import time as _time

    if plan is None:
        # force skips the diff entirely, so the remote listing would be dead
        # work (a minute+ of pagination across 100k+ objects on recovery).
        remote = {} if force else _cdn_s3_objects.list_remote_objects(prefix)
        plan = build_sync_plan(
            local_dir,
            prefix,
            remote,
            ignore_mtime=ignore_mtime,
            force=force,
            exclude_prefixes=exclude_prefixes,
        )
    start = _time.time()

    excluded = exclude_keys or frozenset()
    to_upload = [
        (entry.local_path, entry.key)
        for entry in plan.entries
        if entry.key not in excluded
    ]
    skipped = plan.skipped + (len(plan.entries) - len(to_upload))

    # Upload pass: files in parallel. Sequential upload_file calls capped at
    # ~6 files/s on a 250ms-RTT link (one request per file); 24 workers push
    # the small-file fleet (157k kanji SVGs) through at 50+ files/s.
    from concurrent.futures import ThreadPoolExecutor

    uploaded = 0
    lock = __import__("threading").Lock()

    def _upload_one(item: tuple[Path, str]) -> None:
        nonlocal uploaded
        local_path, key = item
        upload_file(local_path, key, cache_control, dry_run=False)
        with lock:
            uploaded += 1
            done = uploaded
            if done % 500 == 0 or done == len(to_upload):
                elapsed = _time.time() - start
                rate = (skipped + done) / elapsed if elapsed > 0 else 0
                print(
                    f"    [up {done}/{len(to_upload)}] skip={skipped}  "
                    f"{rate:.0f} files/s  {elapsed:.0f}s",
                    flush=True,
                )

    if to_upload:
        with ThreadPoolExecutor(max_workers=24) as pool:
            list(pool.map(_upload_one, to_upload))
