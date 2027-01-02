"""Generate CDN manifest and deploy incrementally to S3.

Single-file orchestrator: generates a local manifest of versioned files,
compares against the remote manifest, uploads the diff, syncs content
directories, then re-publishes the manifest. Cache-Control per object comes
from ``_cdn_cache`` (tiered policy); S3 transport lives in ``_cdn_s3``;
CDN-side HTTP verification lives in ``_cdn_verify``.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

import _cdn_corpus
import _cdn_s3
import _cdn_s3_objects
import _cdn_verify
from _cdn_blob_freshness import assert_rkyv_blobs_fresh
from _cdn_blob_rebuild import regenerate_precompute_blobs, regenerate_rkyv_blobs
from _cdn_deploy_scope import (
    enforce_expect_only,
    normalize_expect_only_prefixes,
    normalize_paths_prefixes,
)
from _cdn_force_all import _force_all_deploy
from _cdn_kanji_art import assert_kanji_art_plausible, generate_kanji_art_manifest
from _cdn_manifest import (
    classify_changed_paths,
    compute_files_to_upload,
    generate_manifest,
    print_multi_origin_warning,
    upload_manifest,
    upload_versioned_files,
)
from _cdn_sync_plan import (
    SyncDirPlan,
    build_sync_plans,
    print_sync_preflight_summary,
    sync_directories,
    unified_deploy_keys,
)
from _cdn_targeted_deploy import TargetedDeployOptions, run_targeted_deploy


def validate_grammar_if_changed(changed: list[str]) -> None:
    """Fail-loud gate: validate grammar_v3.json before it ships (#501).

    Runs only when the grammar corpus is part of this deploy's change set,
    so unrelated CDN deploys are never blocked by in-flight content passes.
    The `--force-all` recovery path bypasses this gate by design.
    """
    if "grammar/grammar_v3.json" not in changed:
        return
    script = Path(__file__).resolve().parent / "validate_grammar_v3.py"
    target = "grammar/grammar_v3.json"
    print(f"\nStep 3.5: Validating {target}...")
    result = subprocess.run(
        [sys.executable, str(script), str(_cdn_corpus.corpus_dir() / target)],
        capture_output=True,
        text=True,
        check=False,
    )
    for line in result.stdout.strip().splitlines():
        print(f"  {line}")
    for line in result.stderr.strip().splitlines():
        print(f"  {line}", file=sys.stderr)
    if result.returncode != 0:
        print(
            f"  {target} FAILED validation — deploy aborted",
            file=sys.stderr,
        )
        sys.exit(1)


def parse_cli(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Deploy CDN to S3")
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Show what would be deployed without actually uploading",
    )
    parser.add_argument(
        "--force",
        action="store_true",
        help="Force upload all versioned files, ignoring manifest comparison, "
        "and re-upload every sync-dir file, skipping the size/mtime diff. "
        "The latter is the recovery path for a same-size content edit in a "
        "size-only (truly-static) directory, which the size comparison "
        "cannot detect. Use when CDN actual files are stale but the "
        "manifest is current.",
    )
    parser.add_argument(
        "--force-all",
        action="store_true",
        help="Upload EVERYTHING from cdn/ to R2 via boto3 only. Skips all "
        "remote reads (aws CLI). Use for initial deploy or when aws CLI is "
        "broken. Shows progress bar per directory.",
    )
    parser.add_argument(
        "--verify-remote",
        action="store_true",
        help="Download remote files and verify actual hash matches manifest. "
        "Use to diagnose CDN/S3 inconsistencies. Read-only, never uploads.",
    )
    parser.add_argument(
        "--verbose",
        action="store_true",
        help="Also list unchanged files in the comparison step (default: quiet)",
    )
    parser.add_argument(
        "--expect-only",
        action="append",
        default=None,
        metavar="PREFIX",
        help="Repeatable. Refuse the deploy (exit 1, before any upload) when "
        "the changed set — versioned files plus sync would-upload keys — "
        "contains a path outside every given prefix (e.g. "
        "--expect-only dictionary/). manifest.json is never in scope: "
        "publishing it is mandatory for every successful deploy. "
        "Incompatible with --force-all. With --paths, the guard applies "
        "to the selected set only.",
    )
    parser.add_argument(
        "--paths",
        action="append",
        default=None,
        metavar="PATH",
        help="Repeatable. Targeted mode (uwuwu #2509): upload exactly the "
        "selected keys — a directory prefix (segment boundary) or an exact "
        "key, e.g. --paths fonts/ — with the _cdn_cache Cache-Control "
        "policy, without Step 0 and without ever writing or publishing "
        "manifest.json. Only stable sync families are allowed "
        "(SIZE_ONLY_SYNC_DIRS plus pitch/audio); a selection intersecting "
        "a versioned key, manifest.json, or a non-allowlist family "
        "refuses (exit 1) before any listing or upload. Glob characters "
        "(* ? [ ]) are refused. Empty selection exits 1. "
        "Incompatible with --force-all and --verify-remote.",
    )
    parser.add_argument(
        "--ignore-mtime",
        action="store_true",
        help="Force size-only comparison in ALL synced directories "
        "(truly-static dirs in SIZE_ONLY_SYNC_DIRS always compare by "
        "size only). Use on machines that are not the deploy origin: a "
        "cdn/ checkout copied after the last deploy has fresh mtimes "
        "everywhere, and the mtime rule would re-upload the whole "
        "static tree.",
    )
    return parser.parse_args(argv)


def refuse_conflicting_modes(args: argparse.Namespace) -> None:
    """Exit 1 before any work when two modes cannot both be honoured.

    --force-all uploads the whole corpus without remote reads, so neither
    a scope (--expect-only) nor a selection (--paths) is evaluated on that
    path; --verify-remote uploads nothing, so a selection is void there.
    """
    expect_only_raw = args.expect_only or []
    paths_raw = args.paths or []
    if args.force_all and (expect_only_raw or paths_raw):
        other = "--expect-only" if expect_only_raw else "--paths"
        print(
            f"ERROR: --force-all противоречит {other}: recovery-путь "
            "заливает весь корпус без remote-сверки, скоуп там не исполняется; "
            "деплой остановлен (ничего не залито)",
            file=sys.stderr,
        )
        sys.exit(1)
    if args.verify_remote and paths_raw:
        print(
            "ERROR: --verify-remote противоречит --paths: verify "
            "read-only и ничего не заливает, точечный режим там не "
            "исполняется; запуск остановлен",
            file=sys.stderr,
        )
        sys.exit(1)


def run_verify_remote(args: argparse.Namespace) -> None:
    """--verify-remote: read-only hash check of the CDN, nothing uploaded."""
    warn_and_ignore = [
        name
        for name, enabled in (
            ("--force", args.force),
            ("--dry-run", args.dry_run),
            ("--verbose", args.verbose),
            ("--expect-only", bool(args.expect_only)),
        )
        if enabled
    ]
    if warn_and_ignore:
        print(
            "WARNING: --verify-remote is read-only and ignores "
            f"{', '.join(warn_and_ignore)}",
            file=sys.stderr,
        )
    cdn_base_url = _cdn_verify.get_cdn_base_url()
    if not cdn_base_url:
        print(
            "ERROR: ORIGA_CDN_BASE_URL is not set; cannot verify remote",
            file=sys.stderr,
        )
        sys.exit(1)
    if _cdn_verify.verify_remote(cdn_base_url) != 0:
        sys.exit(1)


def generate_bundles() -> None:
    """Step 0: run the bundle scripts so their hashes enter the manifest."""
    print("Step 0: Generating bundles...")
    for script in ["bundle_phrases_data.py", "bundle_kanji_svgs.py"]:
        script_path = Path(__file__).resolve().parent / script
        if not script_path.is_file():
            print(f"  {script} not found, skipping")
            continue
        result = subprocess.run(
            [sys.executable, str(script_path)],
            capture_output=True,
            text=True,
            cwd=str(script_path.parent),
            check=False,
        )
        if result.returncode != 0:
            print(f"  {script} FAILED: {result.stderr}", file=sys.stderr)
            sys.exit(1)
        for line in result.stdout.strip().splitlines():
            print(f"  {line}")


def prepare_corpus_artifacts(cdn_dir: Path, project_root: Path) -> None:
    """Steps between bundling and the manifest: art invariants and blobs.

    Every check here fails before anything is uploaded; the manifest
    hashes the regenerated blobs, so they are rebuilt first.
    """
    # Kanji art invariant: a local art file the client-side plausibility
    # check would reject must not reach the CDN.
    assert_kanji_art_plausible(cdn_dir)
    # Kanji art manifest (#540): which kanji have per-file SVG art, so
    # clients stop probing missing files with 404s.
    generate_kanji_art_manifest(cdn_dir)
    print("Step 0.5: Regenerating rkyv blobs...")
    regenerate_rkyv_blobs(project_root)
    regenerate_precompute_blobs(project_root)
    assert_rkyv_blobs_fresh(cdn_dir)
    print("  rkyv blobs fresh")


def run_multi_origin_gate(
    cdn_dir: Path,
    manifest: dict,
    remote_manifest: dict | None,
    changed: list[str],
    expect_prefixes: list[str],
    args: argparse.Namespace,
) -> dict[str, SyncDirPlan]:
    """Fixed sequence before any upload (uwuwu #423): warning, versioned
    scope check, sync preflight plans, unified scope check.

    Dry-run never runs the gate: remote=None there is a known lie (NFT-1),
    and it returns no plans — the sync step lists remote itself.
    """
    if args.dry_run:
        print("  гейт отключён в dry-run (remote=None)")
        return {}
    if args.force:
        print(
            "  оператор явно приказал force: предупреждение multi-origin отключено",
            file=sys.stderr,
        )
    else:
        _new_paths, modified_paths = classify_changed_paths(manifest, remote_manifest)
        print_multi_origin_warning(modified_paths)
    enforce_expect_only(changed, expect_prefixes, "versioned")
    sync_plans = build_sync_plans(
        cdn_dir, ignore_mtime=args.ignore_mtime, force=args.force
    )
    print_sync_preflight_summary(sync_plans)
    enforce_expect_only(
        sorted(unified_deploy_keys(changed, sync_plans)),
        expect_prefixes,
        "unified (versioned+sync)",
    )
    return sync_plans


def run_full_deploy(
    args: argparse.Namespace,
    cdn_dir: Path,
    expect_prefixes: list[str],
) -> None:
    """The incremental deploy: bundles, manifest, diff, gate, upload, sync."""
    project_root = Path(__file__).resolve().parent.parent
    generate_bundles()
    prepare_corpus_artifacts(cdn_dir, project_root)

    print("Step 1: Generating local manifest...")
    manifest = generate_manifest(cdn_dir)
    manifest_path = cdn_dir / "manifest.json"
    manifest_path.write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print(f"  {len(manifest['files'])} files hashed -> cdn/manifest.json")

    print("\nStep 2: Fetching remote manifest...")
    remote_manifest = _cdn_s3_objects.download_remote_manifest(args.dry_run)

    print("\nStep 3: Comparing manifests...")
    if args.force:
        print("  Force mode: uploading all versioned files")
    changed, unchanged = compute_files_to_upload(manifest, remote_manifest, args.force)
    print(f"  {len(changed)} changed, {len(unchanged)} unchanged")
    for path in sorted(changed):
        print(f"    + {path}")
    if args.verbose:
        for path in sorted(unchanged):
            print(f"    = {path}")

    sync_plans = run_multi_origin_gate(
        cdn_dir, manifest, remote_manifest, changed, expect_prefixes, args
    )
    # Only after the gate: no point validating a deploy the gate refused.
    validate_grammar_if_changed(changed)

    print("\nStep 4: Uploading changed versioned files...")
    upload_versioned_files(cdn_dir, changed, args.dry_run)

    print("\nStep 5: Syncing directories...")
    if args.dry_run:
        # No gate in dry-run: the sync step lists remote itself.
        sync_directories(cdn_dir, args.dry_run, args.ignore_mtime, force=args.force)
    else:
        sync_directories(
            cdn_dir,
            args.dry_run,
            args.ignore_mtime,
            force=args.force,
            plans=sync_plans,
            uploaded_keys=set(changed),
        )

    print("\nStep 6: Uploading manifest...")
    upload_manifest(cdn_dir, args.dry_run)

    print("\nDone!")


def main() -> None:
    args = parse_cli()
    refuse_conflicting_modes(args)
    if args.force_all:
        _force_all_deploy(args.dry_run)
        return
    if args.verify_remote:
        run_verify_remote(args)
        return
    try:
        expect_prefixes = normalize_expect_only_prefixes(args.expect_only or [])
        paths_prefixes = normalize_paths_prefixes(args.paths or [])
    except ValueError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        sys.exit(1)
    if args.dry_run:
        print("=== DRY RUN ===\n")
    cdn_dir = _cdn_corpus.corpus_dir()
    if not cdn_dir.is_dir():
        print(f"ERROR: {cdn_dir} not found", file=sys.stderr)
        sys.exit(1)
    # Targeted mode (uwuwu #2509): before Step 0 — no bundles, no rkyv,
    # no manifest generation/write/publish on this path at all.
    if paths_prefixes:
        run_targeted_deploy(
            cdn_dir,
            paths_prefixes,
            expect_prefixes,
            TargetedDeployOptions(
                dry_run=args.dry_run, force=args.force, ignore_mtime=args.ignore_mtime
            ),
        )
        return
    run_full_deploy(args, cdn_dir, expect_prefixes)


if __name__ == "__main__":
    main()
