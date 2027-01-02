"""Scope rules of a CDN deploy: synced families and path selections.

SYNC_DIRS is the allowlist of synced families; a selection (--paths,
--expect-only) is normalized here, checked for the families it
intersects, refused for the classes a targeted deploy may not touch, and
used to cut a sync plan down to the selected keys.
"""

from __future__ import annotations

from typing import Final
from pathlib import Path
import sys

import _cdn_s3
import _cdn_s3_sync

from _cdn_manifest import collect_versioned_files


SYNC_DIRS = [
    # Word examples (#528): index + numbered data chunks, release-updated.
    "examples",
    # Word-example TTS audio (#528): generated opus per sentence id,
    # immutable. Cache-Control precedence does NOT depend on this list's
    # order — it lives in _cdn_cache.cache_control_for's if-chain; the
    # parent examples/ walk excludes this subtree via the child-SYNC_DIR
    # rule in sync_directories so its header can never leak onto audio.
    "examples/audio",
    # Counter-suffix TTS audio (uwuwu#1038): immutable, content-addressed
    # keys under counters/audio/ — same tier and change-detection as the
    # other generated audio prefixes.
    "counters/audio",
    "kanji_animations",
    "kanji_frames",
    "ndlocr",
    "phrases/audio",
    "phrases/data",
    # Tokenization precompute blobs (#521): cache-busted by the phrase
    # index hash exactly like the data chunks they mirror.
    "phrases/precomputed",
    # Pitch-accent audio (hash-named .opus, 111k files): referenced by
    # pitch/index.json; missing from SYNC_DIRS during the 2026-09-19 bucket
    # migration, which left word audio prefetch 404-ing on the new origin.
    "pitch/audio",
    "whisper",
    "fonts",
    "well_known_set/duolingo",
    "well_known_set/irodori_nyuumon",
    "well_known_set/irodori_shokyuu1",
    "well_known_set/irodori_shokyuu2",
    "well_known_set/migii",
    "well_known_set/minna_n5",
    "well_known_set/minna_n4",
    "well_known_set/minna_n3",
    "well_known_set/minna_n2",
    "well_known_set/spy_family",
]


# Sync dirs whose content is truly static (immutable Cache-Control tier in
# _cdn_cache.py): audio, ML models, stroke art, content-addressed fonts. Their
# content changes only through deliberate regeneration, and the generator
# never re-emits a different file under the same byte size in practice, so a
# matching size means identical content. Change detection for these dirs trusts
# byte size only (#551): the mtime rule is unreliable on a git working tree —
# a branch switch/merge refreshes local mtimes in bulk, and every deploy then
# "sees" 100k+ unchanged audio files as changed (a projected 4+ hour
# full re-upload, observed since 2026-06).
SIZE_ONLY_SYNC_DIRS: Final[frozenset[str]] = frozenset(
    {
        "examples/audio",
        "counters/audio",
        "fonts",
        "kanji_animations",
        "kanji_frames",
        "ndlocr",
        "phrases/audio",
        "whisper",
    }
)


# Allowlist for the targeted ``--paths`` mode (uwuwu #2509, owner decision
# 14.12.2026 "only stable families"): the size-only families plus
# ``pitch/audio`` (hash-named opus, content-addressed). A new sync family
# enters targeted mode only through an explicit edit here with a reason —
# mutable chunks (``phrases/data/``, ``phrases/precomputed/``, the
# non-audio part of ``examples/``) ship through a full deploy with a
# published manifest only.
TARGETED_SYNC_DIRS: Final[frozenset[str]] = SIZE_ONLY_SYNC_DIRS | {"pitch/audio"}


def _child_sync_dir_prefixes(dir_name: str) -> list[str]:
    """Exclusion prefixes (relative to ``dir_name``'s local dir) for every
    SYNC_DIR nested under it. The parent walk must skip child subtrees —
    they have their own Cache-Control tier, and uploading them from the
    parent (regular sync or ``--force``/``--force-all``) would stamp the
    parent's header on them: the examples/ → examples/audio/ race that
    shipped immutable audio with max-age=30 on the first deploy.
    """
    return [
        f"{d[len(dir_name) + 1 :]}/" for d in SYNC_DIRS if d.startswith(dir_name + "/")
    ]


def _normalize_scope_prefixes(
    raw_prefixes: list[str] | None, flag: str, *, reject_glob: bool = False
) -> list[str]:
    """Fail-closed normalization shared by ``--expect-only`` and ``--paths``.

    Strips a trailing ``/`` and leading ``./``; empty prefix, ``.``,
    absolute paths, backslashes and empty/``.``/``..`` segments are refused
    with ValueError before any deploy work happens. ``reject_glob`` (used
    for ``--paths``) additionally refuses ``* ? [ ]`` with a hint, because
    targeted scope is a directory prefix or an exact key, never a pattern.
    Error wording for ``--expect-only`` stays byte-identical to the
    original dedicated normalizer.
    """
    normalized: list[str] = []
    for raw in raw_prefixes or []:
        prefix = raw.strip()
        while prefix.startswith("./"):
            prefix = prefix[2:]
        prefix = prefix.rstrip("/")
        if reject_glob and any(ch in prefix for ch in "*?[]"):
            raise ValueError(
                f"invalid {flag} prefix: {raw!r} "
                "(glob is not supported: use a directory prefix or an exact key)"
            )
        if (
            not prefix
            or prefix == "."
            or prefix.startswith("/")
            or "\\" in prefix
            or any(seg in ("", ".", "..") for seg in prefix.split("/"))
        ):
            raise ValueError(f"invalid {flag} prefix: {raw!r}")
        normalized.append(prefix)
    return normalized


def normalize_expect_only_prefixes(
    raw_prefixes: list[str] | None,
) -> list[str]:
    """Fail-closed normalization of ``--expect-only`` prefixes."""
    return _normalize_scope_prefixes(raw_prefixes, "--expect-only")


def normalize_paths_prefixes(raw_prefixes: list[str] | None) -> list[str]:
    """Fail-closed normalization of ``--paths`` prefixes (glob refused)."""
    return _normalize_scope_prefixes(raw_prefixes, "--paths", reject_glob=True)


def _path_in_scope(path: str, prefixes: list[str]) -> bool:
    # Prefixes arrive normalized from main; rstrip keeps direct callers with
    # a trailing-slash prefix honest too.
    return any(
        path == p.rstrip("/") or path.startswith(p.rstrip("/") + "/") for p in prefixes
    )


# --- Targeted mode (--paths, uwuwu #2509) ------------------------------------
#
# Upload exactly the selected keys of the stable sync families, with the
# _cdn_cache policy, without Step 0, without any manifest write or publish.
# Refusal is by scope membership, not by diff status: a versioned key,
# manifest.json, or a local file of a non-allowlist sync family inside the
# selection refuses before any listing or upload (so --force opens no
# bypass).


def _scopes_intersect(a: str, b: str) -> bool:
    """True when a directory prefix and a path prefix overlap either way."""
    return a == b or a.startswith(b + "/") or b.startswith(a + "/")


def expect_only_violations(paths: list[str], prefixes: list[str]) -> list[str]:
    """Paths outside every ``--expect-only`` prefix (empty when no prefixes)."""
    if not prefixes:
        return []
    return sorted(p for p in paths if not _path_in_scope(p, prefixes))


def enforce_expect_only(
    paths: list[str], prefixes: list[str], scope_label: str
) -> None:
    """Refuse the deploy (exit 1) when ``paths`` leave the declared scope."""
    violations = expect_only_violations(paths, prefixes)
    if not violations:
        return
    print(
        f"ERROR: --expect-only refusal ({scope_label}): changed-сет выходит "
        "за заявленный скоуп; деплой остановлен до заливки "
        "(ничего не залито):",
        file=sys.stderr,
    )
    for path in violations:
        print(f"  OUT-OF-SCOPE {path}", file=sys.stderr)
    sys.exit(1)


def intersecting_sync_dirs(
    selection: list[str], candidates: list[str] | None = None
) -> list[str]:
    """SYNC_DIRs (in SYNC_DIRS order) intersecting any selection prefix."""
    return [
        d
        for d in (candidates if candidates is not None else SYNC_DIRS)
        if any(_scopes_intersect(d, p) for p in selection)
    ]


def targeted_allowed_dirs(selection: list[str]) -> list[str]:
    """Allowlist families intersecting the selection, in SYNC_DIRS order."""
    return [d for d in intersecting_sync_dirs(selection) if d in TARGETED_SYNC_DIRS]


def _local_sync_keys(cdn_dir: Path, dir_name: str) -> list[str]:
    """Local keys of one sync family, mirroring ``build_sync_plan``'s walk
    (``README.md`` skipped, child SYNC_DIR subtrees excluded)."""
    local_dir = cdn_dir / dir_name
    if not local_dir.is_dir():
        return []
    excludes = _child_sync_dir_prefixes(dir_name)
    keys: list[str] = []
    for local_path in sorted(local_dir.rglob("*")):
        if not local_path.is_file() or local_path.name == "README.md":
            continue
        rel = local_path.relative_to(local_dir).as_posix()
        if any(rel.startswith(e) for e in excludes):
            continue
        keys.append(f"{dir_name}/{rel}")
    return keys


def targeted_refusal_keys(cdn_dir: Path, selection: list[str]) -> list[tuple[str, str]]:
    """(key, reason) pairs that refuse targeted mode, sorted by key.

    A key is refused by mere membership in the selection: versioned keys
    (``collect_versioned_files``), ``manifest.json``, and local files of
    intersecting non-allowlist sync families. Versioned wins over the
    sync-family reason for the versioned ∩ sync overlap.
    """
    refusals: dict[str, str] = {}
    for key in collect_versioned_files(cdn_dir):
        if _path_in_scope(key, selection):
            refusals[key] = (
                "versioned (manifest-tracked) key: targeted mode never "
                "uploads it; a full deploy with a published manifest ships it"
            )
    if _path_in_scope("manifest.json", selection):
        refusals["manifest.json"] = (
            "manifest.json is published only by a full deploy; targeted "
            "mode never writes or publishes a manifest"
        )
    forbidden = [
        d for d in intersecting_sync_dirs(selection) if d not in TARGETED_SYNC_DIRS
    ]
    for dir_name in forbidden:
        for key in _local_sync_keys(cdn_dir, dir_name):
            if _path_in_scope(key, selection) and key not in refusals:
                refusals[key] = (
                    f"sync family {dir_name!r} is outside the targeted "
                    "allowlist (stable families only, uwuwu #2509); a full "
                    "deploy with a published manifest ships it"
                )
    return sorted(refusals.items())


def filter_sync_plan_to_scope(
    plan: "_cdn_s3_sync.SyncPlan", selection: list[str]
) -> "_cdn_s3_sync.SyncPlan":
    """Keep only the plan entries whose key falls inside the selection.

    ``skipped`` is zeroed: the family-wide skip count describes files the
    filter dropped from execution, not this selection, and carrying it
    would make ``sync_directory`` progress lines report the whole family's
    skips against the filtered plan.
    """
    return _cdn_s3_sync.SyncPlan(
        prefix=plan.prefix,
        entries=tuple(
            entry for entry in plan.entries if _path_in_scope(entry.key, selection)
        ),
        skipped=0,
    )
