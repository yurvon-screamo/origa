"""``--force-all`` recovery path of the CDN deploy.

Uploads the whole corpus through boto3 without any remote read: no
manifest download, no object listing. Used for the first deploy or when
the aws CLI is broken.
"""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path
import json
import sys

from _cdn_deploy_scope import SYNC_DIRS
import _cdn_cache
import _cdn_corpus
import _cdn_s3
import _cdn_s3_sync
from _cdn_deploy_scope import _child_sync_dir_prefixes
from _cdn_blob_freshness import assert_rkyv_blobs_fresh
from _cdn_manifest import collect_versioned_files
from _cdn_manifest import generate_manifest
from _cdn_blob_rebuild import regenerate_rkyv_blobs


def upload_every_versioned(cdn_dir: Path, dry_run: bool) -> int:
    """Step 2 of the force path: every versioned file, missing ones skipped."""
    versioned = collect_versioned_files(cdn_dir)
    print(f"\nStep 2: Versioned files ({len(versioned)})...")
    for relative_path in versioned:
        local_path = cdn_dir / relative_path
        if not local_path.is_file():
            print(f"  SKIP {relative_path} (not found)", flush=True)
            continue
        cache_control = _cdn_cache.cache_control_for(relative_path)
        _cdn_s3_sync.upload_file(local_path, relative_path, cache_control, dry_run)
    print(f"  {len(versioned)} versioned files done", flush=True)
    return len(versioned)


def _files_under(local_dir: Path, child_excludes: list[str]) -> list[Path]:
    """Files of a sync family without READMEs and child families.

    Same child-subtree exclusion as sync_directories: --force-all must not
    re-upload a child SYNC_DIR (e.g. examples/audio/) under the parent's
    release-updated header — the invariant the first deploy raced against
    (audio went up with max-age=300 first).
    """
    return [
        p
        for p in sorted(local_dir.rglob("*"))
        if p.is_file()
        and p.name != "README.md"
        and not any(
            p.relative_to(local_dir).as_posix().startswith(e) for e in child_excludes
        )
    ]


def upload_whole_family(
    cdn_dir: Path, dir_name: str, dry_run: bool, clock: Callable[[], float]
) -> None:
    """Upload one sync family whole, with a progress line every 200 files."""
    local_dir = cdn_dir / dir_name
    if not local_dir.is_dir():
        print(f"  {dir_name}/ — not found locally, skipping", flush=True)
        return
    cache_control = _cdn_cache.cache_control_for(dir_name + "/")
    all_files = _files_under(local_dir, _child_sync_dir_prefixes(dir_name))
    total = len(all_files)
    if total == 0:
        print(f"  {dir_name}/ — empty", flush=True)
        return

    start = clock()
    base_prefix = dir_name.rstrip("/") + "/"
    print(f"  {dir_name}/ [{total} files, {cache_control}]", flush=True)

    for i, local_path in enumerate(all_files, 1):
        key = base_prefix + local_path.relative_to(local_dir).as_posix()
        _cdn_s3_sync.upload_file(local_path, key, cache_control, dry_run)

        if i % 200 == 0 or i == total:
            elapsed = clock() - start
            rate = i / elapsed if elapsed > 0 else 0
            pct = i * 100 // total
            print(
                f"    [{i}/{total}] {pct}%  up={i}  {rate:.0f} files/s  {elapsed:.0f}s",
                flush=True,
            )


def _force_all_deploy(dry_run: bool) -> None:
    """Upload everything from cdn/ to S3 via boto3 only (no aws CLI).

    Skips all remote reads (manifest download, remote object listing).
    Uploads versioned files and syncs all directories. Shows progress per dir.
    """
    import time

    project_root = Path(__file__).resolve().parent.parent
    cdn_dir = _cdn_corpus.corpus_dir()
    if not cdn_dir.is_dir():
        print(f"ERROR: {cdn_dir} not found", file=sys.stderr)
        sys.exit(1)

    print("=== FORCE-ALL DEPLOY (boto3 only, no remote reads) ===\n", flush=True)

    # Regenerate pre-parsed rkyv blobs first (fail-loud, same contract as
    # the incremental path — a force deploy with stale blobs would publish
    # a manifest that poisons every rkyv client).
    print("Step 0: Regenerating rkyv blobs...", flush=True)
    regenerate_rkyv_blobs(project_root)
    assert_rkyv_blobs_fresh(cdn_dir)
    print("  rkyv blobs fresh", flush=True)

    print("Step 1: Manifest...", flush=True)
    manifest = generate_manifest(cdn_dir)
    manifest_path = cdn_dir / "manifest.json"
    manifest_path.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    cc = _cdn_cache.cache_control_for("manifest.json")
    _cdn_s3_sync.upload_file(manifest_path, "manifest.json", cc, dry_run)
    print(f"  manifest.json uploaded ({len(manifest['files'])} files)", flush=True)

    upload_every_versioned(cdn_dir, dry_run)

    print("\nStep 3: Sync directories...", flush=True)
    for dir_name in SYNC_DIRS:
        upload_whole_family(cdn_dir, dir_name, dry_run, time.time)

    print("\nForce-all deploy complete!", flush=True)
