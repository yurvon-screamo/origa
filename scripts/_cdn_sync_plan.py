"""Sync plans for the synced CDN families.

A plan per family says which keys to upload and why (changed, missing,
size-only), the preflight summary prints it, and the execution pass
syncs each family under its Cache-Control with child families excluded.
"""

from __future__ import annotations

from collections import Counter
from typing import NamedTuple
from pathlib import Path

import _cdn_cache
import _cdn_s3
import _cdn_s3_sync
import _cdn_s3_objects

from _cdn_deploy_scope import SIZE_ONLY_SYNC_DIRS, SYNC_DIRS, _child_sync_dir_prefixes


class SyncDirPlan(NamedTuple):
    """Preflight plan for one SYNC_DIR plus its comparison mode."""

    dir_name: str
    plan: _cdn_s3_sync.SyncPlan
    size_only: bool


def build_sync_plans(
    cdn_dir: Path,
    ignore_mtime: bool = False,
    force: bool = False,
    only_dirs: list[str] | None = None,
) -> dict[str, SyncDirPlan]:
    """Build the sync diff for every present SYNC_DIR before any upload.

    Lists remote once per family (skipped under ``force``, as before); the
    listing is consumed while building each plan's entries — the plan itself
    stores entries and skip count, not the listing snapshot. Step 5 executes
    the entries without re-listing. ``only_dirs`` restricts the diff to the
    named families (targeted ``--paths`` mode, uwuwu #2509); the default
    ``None`` covers every SYNC_DIR, so existing callers are unchanged.
    """
    wanted = set(only_dirs) if only_dirs is not None else None
    plans: dict[str, SyncDirPlan] = {}
    for dir_name in SYNC_DIRS:
        if wanted is not None and dir_name not in wanted:
            continue
        local_dir = cdn_dir / dir_name
        if not local_dir.is_dir():
            continue
        effective = ignore_mtime or dir_name in SIZE_ONLY_SYNC_DIRS
        remote = {} if force else _cdn_s3_objects.list_remote_objects(dir_name)
        plan = _cdn_s3_sync.build_sync_plan(
            local_dir,
            dir_name,
            remote,
            ignore_mtime=effective,
            force=force,
            exclude_prefixes=_child_sync_dir_prefixes(dir_name),
        )
        plans[dir_name] = SyncDirPlan(dir_name=dir_name, plan=plan, size_only=effective)
    return plans


def print_sync_preflight_summary(plans: dict[str, SyncDirPlan]) -> None:
    """Per-family would-upload counts with reasons, before any upload."""
    print("\nSync preflight (before Step 4):")
    for entry in plans.values():
        counts = Counter(e.reason for e in entry.plan.entries)
        mode = "size-only" if entry.size_only else "size+mtime"
        reasons = ", ".join(f"{r}={counts[r]}" for r in sorted(counts))
        line = (
            f"  {entry.dir_name}/ [{mode}] would upload "
            f"{len(entry.plan.entries)} file(s), skipped={entry.plan.skipped}"
        )
        if reasons:
            line += f" ({reasons})"
        if entry.size_only:
            line += " — size-only: сигнатура отстающего сида по mtime не применяется"
        elif counts.get(_cdn_s3_sync.SYNC_REASON_SAME_SIZE_NEWER_MTIME):
            line += (
                f" — WARNING: same-size-newer-mtime="
                f"{counts[_cdn_s3_sync.SYNC_REASON_SAME_SIZE_NEWER_MTIME]}"
                " (возможна сигнатура отстающего сида)"
            )
        print(line)


def unified_deploy_keys(changed: list[str], plans: dict[str, SyncDirPlan]) -> set[str]:
    """Versioned changed ∪ sync would-upload keys, deduped by key."""
    keys = set(changed)
    for entry in plans.values():
        keys.update(entry.plan.keys)
    return keys


def cache_control_mismatches(pairs: list[tuple[str, str]]) -> list[str]:
    """Selected keys whose per-key Cache-Control differs from the
    per-family header the execution pass would stamp (``sync_directory``
    takes one header per family). Today the two sources agree for every
    allowlist family; a future per-key exception inside a family (the
    ``dictionaries/JmdictFurigana.rkyv`` shape) would otherwise silently
    diverge the printed header from the uploaded one."""
    mismatches: list[str] = []
    for key, dir_name in pairs:
        if _cdn_cache.cache_control_for(key) != _cdn_cache.cache_control_for(
            dir_name + "/"
        ):
            mismatches.append(key)
    return mismatches


def sync_directories(
    cdn_dir: Path,
    dry_run: bool,
    ignore_mtime: bool = False,
    force: bool = False,
    plans: dict[str, SyncDirPlan] | None = None,
    uploaded_keys: set[str] | None = None,
) -> None:
    """Sync all SYNC_DIRS; size-only change detection for truly-static ones.

    ``ignore_mtime`` (CLI ``--ignore-mtime``) forces size-only comparison for
    every directory. Additionally, dirs in SIZE_ONLY_SYNC_DIRS always compare
    by size only: their content is immutable, so a fresh local mtime from a
    git checkout operation must not trigger a re-upload (#551).

    ``force`` (CLI ``--force``) skips the diff and re-uploads every sync-dir
    file — the recovery path for a same-size content edit in a size-only
    directory.

    ``plans`` (built by :func:`build_sync_plans` in the preflight gate,
    uwuwu #423) executes the already-computed diff without re-listing
    remote; ``uploaded_keys`` are versioned keys Step 4 already uploaded
    (versioned ∩ sync overlap) and are excluded from the execution so a
    stale listing snapshot cannot re-upload them as duplicates.
    """
    print("\nSyncing directories:")
    for dir_name in SYNC_DIRS:
        local_dir = cdn_dir / dir_name
        if not local_dir.is_dir():
            print(f"  {dir_name}/ — not found locally, skipping")
            continue

        # Each SYNC_DIR is homogeneous in update frequency (all-ML, all-art,
        # all-content), so one Cache-Control per directory is correct —
        # except subdirs with their own SYNC_DIRS entry (a different policy):
        # the parent walk must skip them or --force would re-upload them
        # under the parent's Cache-Control header.
        cache_control = _cdn_cache.cache_control_for(dir_name + "/")
        child_excludes = _child_sync_dir_prefixes(dir_name)
        planned = plans.get(dir_name) if plans else None
        if planned is not None:
            marker = " (size-only)" if planned.size_only else ""
            print(f"  {dir_name}/  [{cache_control}]{marker}")
            _cdn_s3_sync.sync_directory(
                local_dir,
                dir_name,
                cache_control,
                dry_run,
                planned.size_only,
                force=force,
                exclude_prefixes=child_excludes,
                plan=planned.plan,
                exclude_keys=frozenset(uploaded_keys or ()),
            )
            continue
        effective = ignore_mtime or dir_name in SIZE_ONLY_SYNC_DIRS
        marker = " (size-only)" if effective else ""
        print(f"  {dir_name}/  [{cache_control}]{marker}")
        _cdn_s3_sync.sync_directory(
            local_dir,
            dir_name,
            cache_control,
            dry_run,
            effective,
            force=force,
            exclude_prefixes=child_excludes,
        )
