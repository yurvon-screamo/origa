"""Targeted ``--paths`` mode of the CDN deploy (uwuwu #2509).

Uploads exactly the selected keys of the intersecting allowlist
families: no Step 0, no manifest generation, write or publish, no
versioned uploads. The selection is refused, planned, checked and
printed before the first byte goes up.
"""

from __future__ import annotations

from typing import NamedTuple
from pathlib import Path
import sys

from _cdn_sync_plan import SyncDirPlan
import _cdn_cache
import _cdn_s3
import _cdn_s3_sync
from _cdn_deploy_scope import _child_sync_dir_prefixes
from _cdn_kanji_art import assert_selected_kanji_art_plausible
from _cdn_sync_plan import build_sync_plans
from _cdn_sync_plan import cache_control_mismatches
from _cdn_deploy_scope import enforce_expect_only
from _cdn_deploy_scope import filter_sync_plan_to_scope
from _cdn_deploy_scope import targeted_allowed_dirs
from _cdn_deploy_scope import targeted_refusal_keys


class TargetedDeployOptions(NamedTuple):
    """CLI switches threaded into :func:`run_targeted_deploy`."""

    dry_run: bool
    force: bool
    ignore_mtime: bool


def plan_targeted_selection(
    cdn_dir: Path,
    selection: list[str],
    options: TargetedDeployOptions,
) -> tuple[dict[str, SyncDirPlan], list[_cdn_s3_sync.SyncPlanEntry], int]:
    """Refuse, then cut the families' sync plans down to the selection.

    Returns the per-family plans, the selected entries and the number of
    entries of the intersecting families that the selection left out.
    """
    refusals = targeted_refusal_keys(cdn_dir, selection)
    if refusals:
        print(
            "ERROR: --paths refusal: выбор пересекается с запрещёнными "
            "классами; остановлено до листинга и заливки (ничего не залито):",
            file=sys.stderr,
        )
        for key, reason in refusals:
            print(f"  REFUSED {key}: {reason}", file=sys.stderr)
        sys.exit(1)

    assert_selected_kanji_art_plausible(cdn_dir, selection)

    # build_sync_plans skips the remote listing under force (remote={}),
    # so --force lists nothing in either phase; dry-run lists once per
    # intersecting family because targeted diff is the point of the mode.
    plans = build_sync_plans(
        cdn_dir,
        ignore_mtime=options.ignore_mtime,
        force=options.force,
        only_dirs=targeted_allowed_dirs(selection),
    )

    selected_plans: dict[str, SyncDirPlan] = {}
    selected_entries: list[_cdn_s3_sync.SyncPlanEntry] = []
    unselected_count = 0
    for dir_name, planned in plans.items():
        filtered = filter_sync_plan_to_scope(planned.plan, selection)
        unselected_count += len(planned.plan.entries) - len(filtered.entries)
        selected_plans[dir_name] = SyncDirPlan(
            dir_name=dir_name, plan=filtered, size_only=planned.size_only
        )
        selected_entries.extend(filtered.entries)
    return selected_plans, selected_entries, unselected_count


def check_targeted_selection(
    selected_plans: dict[str, SyncDirPlan],
    selected_keys: list[str],
    expect_prefixes: list[str],
) -> None:
    """Exit 1 before any upload on an empty or inconsistent selection.

    --expect-only guards the selected set only here: drift outside the
    selection is the "unselected" counter, not a refusal. The per-key
    headers printed below must equal the per-family header the execution
    pass stamps, so a diverging key is refused.
    """
    enforce_expect_only(selected_keys, expect_prefixes, "targeted")

    if not selected_keys:
        print(
            "ERROR: --paths: пустой выбор — ни один ключ пересечённых "
            "семейств не попадает в выбор (ничего не залито); проверь "
            "--paths либо ключи уже актуальны на CDN",
            file=sys.stderr,
        )
        sys.exit(1)

    mismatched = cache_control_mismatches(
        [
            (entry.key, dir_name)
            for dir_name, planned in selected_plans.items()
            for entry in planned.plan.entries
        ]
    )
    if mismatched:
        print(
            "ERROR: --paths: Cache-Control ключа расходится с заголовком "
            "семейства (печать и заливка разойдутся); остановлено до "
            "заливки (ничего не залито):",
            file=sys.stderr,
        )
        for key in mismatched:
            print(f"  MISMATCH {key}", file=sys.stderr)
        sys.exit(1)


def print_targeted_selection(
    selected_entries: list[_cdn_s3_sync.SyncPlanEntry],
    selected_plans: dict[str, SyncDirPlan],
    unselected_count: int,
    force: bool,
) -> None:
    print(f"\nTargeted deploy (--paths): {len(selected_entries)} key(s) selected")
    for entry in selected_entries:
        cache_control = _cdn_cache.cache_control_for(entry.key)
        print(f"  {entry.key}  [{cache_control}] ({entry.reason})")
    if force:
        print(
            f"  неотобранных файлов пересечённых семейств: {unselected_count} "
            "(не заливаются)"
        )
    else:
        print(
            f"  неотобранный дрейф пересечённых семейств: {unselected_count} "
            "(не заливается)"
        )


def sync_selected_families(
    cdn_dir: Path, selected_plans: dict[str, SyncDirPlan], force: bool
) -> None:
    for dir_name, planned in selected_plans.items():
        if not planned.plan.entries:
            continue
        cache_control = _cdn_cache.cache_control_for(dir_name + "/")
        marker = " (size-only)" if planned.size_only else ""
        print(f"  {dir_name}/  [{cache_control}]{marker}")
        _cdn_s3_sync.sync_directory(
            cdn_dir / dir_name,
            dir_name,
            cache_control,
            False,
            planned.size_only,
            force=force,
            exclude_prefixes=_child_sync_dir_prefixes(dir_name),
            plan=planned.plan,
        )


def run_targeted_deploy(
    cdn_dir: Path,
    selection: list[str],
    expect_prefixes: list[str],
    options: TargetedDeployOptions,
) -> None:
    """Targeted ``--paths`` mode (uwuwu #2509): upload exactly the selected
    keys of the intersecting allowlist families. No Step 0, no manifest
    generation/write/publish, no versioned uploads — see the module gate
    notes above :func:`targeted_refusal_keys`."""
    selected_plans, selected_entries, unselected_count = plan_targeted_selection(
        cdn_dir, selection, options
    )
    selected_keys = [entry.key for entry in selected_entries]
    check_targeted_selection(selected_plans, selected_keys, expect_prefixes)
    print_targeted_selection(
        selected_entries, selected_plans, unselected_count, options.force
    )

    if options.dry_run:
        print("  [DRY-RUN] ничего не залито, манифест не публикуется")
        return

    sync_selected_families(cdn_dir, selected_plans, options.force)
    print("\nTargeted deploy complete! (manifest.json не опубликован)")
