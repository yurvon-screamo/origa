"""Part of _cdn_s3_d.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from datetime import datetime
from pathlib import Path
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


def list_remote_objects(prefix: str) -> dict[str, RemoteObject]:
    """Map remote object keys under ``prefix`` to size + last-modified time.

    Paginates list-objects-v2 fully. ``sync_directory`` diffs this against
    local files. Change detection depends on the directory's cache tier:
    release-updated dirs compare size + mtime; truly-static dirs (immutable
    content — audio, models, stroke art, fonts) compare byte size only,
    because a git checkout refreshes local mtimes in bulk and the mtime rule
    would otherwise re-upload 100k+ unchanged files on every deploy (#551).
    """
    client = _s3_upload_client()
    normalized = prefix if prefix.endswith("/") else prefix + "/"
    objects: dict[str, RemoteObject] = {}
    paginator = client.get_paginator("list_objects_v2")
    for page in paginator.paginate(Bucket=S3_BUCKET, Prefix=normalized):
        for obj in page.get("Contents", []):
            obj_key = obj.get("Key")
            if not isinstance(obj_key, str):
                continue
            last_modified = obj.get("LastModified")
            last_modified_epoch = (
                last_modified.timestamp()
                if isinstance(last_modified, datetime)
                else 0.0
            )
            objects[obj_key] = RemoteObject(
                int(obj.get("Size", 0)), last_modified_epoch
            )
    return objects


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
        remote = {} if force else list_remote_objects(prefix)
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
