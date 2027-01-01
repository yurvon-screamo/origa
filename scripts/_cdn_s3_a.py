"""Part of _cdn_s3.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
from pathlib import Path
from typing import TYPE_CHECKING, NamedTuple

class ObjectMetadata(NamedTuple):
    cache_control: str | None
    content_length: int | None
    checksum_sha256: str | None = None

class RemoteObject(NamedTuple):
    size: int
    last_modified_epoch: float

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
