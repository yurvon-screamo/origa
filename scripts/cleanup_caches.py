"""Clean GitHub Actions caches by ref age, family dedupe, orphans and budget.

The logic lived in a large quoted heredoc in .github/workflows/cleanup-cache.yml.
actionlint passed that heredoc to shellcheck as bash and could hang before
reporting any finding (uwuwu#2015). Keep the workflow to a single command.

Inputs stay in the environment: GH_TOKEN, GH_REPO for the gh CLI, and
DRY_RUN=true to report decisions without deleting caches.
"""

import json
import os
import re
import subprocess
import sys
from datetime import datetime, timezone
from itertools import takewhile
from typing import Any

Cache = dict[str, Any]
DeletionPlan = dict[int, tuple[Cache, str]]

DRY_RUN = os.environ.get("DRY_RUN", "false") == "true"
MASTER = "refs/heads/master"
# Caches on PR-merge and tag refs are unreachable from any other
# ref, so they only serve re-runs of the run that saved them. Keep
# a short debugging window. NB: the API reports tag caches as
# "refs/heads/refs/tags/<tag>" — the only reliable master test is
# string equality. If a long-lived branch ever appears, exclude
# its ref here the same way.
NON_MASTER_TTL_DAYS = 1
# Master keys matching no current family or seed below are
# version-bump leftovers (e.g. a superseded xwin-v17); give them a
# grace period before removal.
MASTER_ORPHAN_DAYS = 14

# Repo cache budget (GH Actions). Projected total after all
# planned deletions drives the three reactions: warn at 80%,
# evict from 95% down to 85%, fail the job if eviction cannot
# get below 95% (protected entries fill the budget).
BUDGET_BYTES = 10_000_000_000
WARN_BYTES = 8_000_000_000
EVICT_AT_BYTES = 9_500_000_000
EVICT_TO_BYTES = 8_500_000_000

# Constant-key seeds (no content hash): tag and PR runs exact-hit
# them, which is what keeps jobs like the Windows cross-build from
# saving fresh copies on isolated refs. Never aged out or evicted
# (on any ref); a version bump changes the key and the old seed is
# then reaped by the orphan rule. NB: trailbase keys lost their
# "-verified" suffix when the pin moved to the Dockerfile (#916).
MASTER_SEEDS = re.compile(
    r"^(xwin-Linux-x86_64-pc-windows-msvc-v\d+"
    r"|trunk-tools-v\d+"
    r"|trailbase-v\d+\.\d+\.\d+(-verified)?"
    r"|frontend-tools-(Linux|macOS|Windows)-(X64|ARM64)-(binstall|trunk|tauri-cli)-v\d+"
    r"|wasm-pack-(Linux|macOS|Windows)-(X64|ARM64)-v\d+\.\d+\.\d+"
    r"|swiftpm-mirror-macOS-swift-rs-v\d+\.\d+\.\d+-tauri-v\d+\.\d+\.\d+-v\d+)$"
)


def gh(*args: str) -> str:
    return subprocess.check_output(["gh", *args], text=True)


def parse_ts(value: str) -> datetime:
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def fetch_all_caches() -> list[Cache]:
    # gh cache list silently caps at the REST per_page limit; page
    # through the API until total_count is reached. Fetch everything
    # BEFORE deleting so page shifts cannot skip entries.
    caches, page = [], 1
    while True:
        data = json.loads(
            gh(
                "api",
                f"repos/{{owner}}/{{repo}}/actions/caches?per_page=100&page={page}",
            )
        )
        batch = data.get("actions_caches", [])
        caches.extend(batch)
        if not batch or len(caches) >= data.get("total_count", 0):
            return caches
        page += 1


# Families whose newest member wins: GitHub's restore-keys
# resolution returns the most recently CREATED matching entry, so
# older family members are unreachable and exist only as dead
# weight (issue #803).
def family_of(key: str) -> str | None:
    if key.startswith("swiftpm-mirror-"):
        # One constant family across swift-rs/tauri version bumps:
        # Rule 2 (newest wins) is what reaps the superseded-pin entry
        # after a bump; the generic rsplit below would put each
        # version in its own family and never dedupe them.
        return "swiftpm-mirror"
    if key.startswith("codeql-overlay-base-database-"):
        # CodeQL default setup: ...-<dbhash>-<lang>-<version>-<commit>-<runid>-1
        return key.rsplit("-", 3)[0]
    prefix = next(
        (
            p
            for p in (
                "Linux-gradle-",
                "macOS-gradle-",
                "Windows-gradle-",
                "cdn-data-v15-",
                "qlty-plugins-",
                "playwright-",
                "setup-uv-",
            )
            if key.startswith(p)
        ),
        None,
    )
    if prefix:
        return key.rsplit("-", 1)[0]
    if key.startswith("cache-apt-pkgs_"):
        # awalsh128/cache-apt-pkgs-action: cache-apt-pkgs_<hash>.
        # Each key is its OWN family on purpose: the GTK set and
        # the protobuf-only entry are different content under
        # different keys, and sharing one family made
        # family-dedupe delete them alternately (26.11 the GTK
        # master copy, 27.11 the protobuf one) — master missed
        # one of the two half the time. Note: a per-key family is
        # always newest-in-family, so Rule 3 never reaps a stale
        # apt key — it expires via GitHub's own 7-day
        # unused-eviction instead. Weight is small (~137 MB max);
        # accepted over another ping-pong.
        return key
    return None


def age_days(cache: Cache, now: datetime) -> float:
    return (now - parse_ts(cache["created_at"])).total_seconds() / 86400


def print_budget_report(caches: list[Cache]) -> None:
    total = sum(c["size_in_bytes"] for c in caches)
    master_total = sum(c["size_in_bytes"] for c in caches if c["ref"] == MASTER)
    print(
        f"=== Cache budget: {total / 1e9:.2f} GB / {BUDGET_BYTES / 1e9:.2f} GB"
        f" ({total / BUDGET_BYTES * 100:.0f}%)"
        f" — master {master_total / 1e9:.2f} GB,"
        f" non-master {(total - master_total) / 1e9:.2f} GB,"
        f" {len(caches)} entries ==="
    )
    families = {}
    for c in caches:
        label = family_of(c["key"]) or c["key"][:60]
        size, count = families.get(label, (0, 0))
        families[label] = (size + c["size_in_bytes"], count + 1)
    print("Top cache families by size:")
    for label, (size, count) in sorted(families.items(), key=lambda item: -item[1][0])[
        :10
    ]:
        print(f"  {label} — {size / 1e6:.0f} MB × {count}")


# Rule 1: non-master refs — short TTL.
# Rule 2: master family dedupe — keep newest per family.
# Rule 3: master orphans — no current family, no seed, idle past
# the grace period.
def plan_rule_deletions(caches: list[Cache], now: datetime) -> DeletionPlan:
    deletions = {}

    def delete(cache, reason):
        deletions[cache["id"]] = (cache, reason)

    for c in caches:
        if c["ref"] != MASTER and age_days(c, now) > NON_MASTER_TTL_DAYS:
            delete(c, f"non-master ref {c['ref']}, {age_days(c, now):.0f}d old")

    master = [c for c in caches if c["ref"] == MASTER]
    families = {}
    for c in master:
        fam = family_of(c["key"])
        if fam:
            families.setdefault(fam, []).append(c)
    newest_in_family = set()
    for fam, members in families.items():
        members.sort(key=lambda c: c["created_at"], reverse=True)
        newest_in_family.add(members[0]["key"])
        for c in members[1:]:
            delete(c, f"superseded by newer {fam} entry")

    protected = newest_in_family | {
        c["key"] for c in master if MASTER_SEEDS.match(c["key"])
    }
    for c in master:
        if c["key"] not in protected and age_days(c, now) > MASTER_ORPHAN_DAYS:
            delete(c, f"master orphan, {age_days(c, now):.0f}d old")

    return deletions


# Budget eviction: FIFO over the oldest non-seed non-master
# entries (created_at asc). On the tick window the difference
# between created_at and last_accessed_at is immaterial. Seeds
# are protected on any ref — toolchain caches saved on PR merge
# refs must survive for reruns; master itself is never evicted.
def plan_budget_eviction(
    caches: list[Cache], deletions: DeletionPlan
) -> tuple[float, list[Cache]]:
    total = sum(c["size_in_bytes"] for c in caches)
    projected = total - sum(c["size_in_bytes"] for c, _ in deletions.values())
    evicted = []
    if projected >= EVICT_AT_BYTES:
        candidates = sorted(
            (
                c
                for c in caches
                if c["ref"] != MASTER and not MASTER_SEEDS.match(c["key"])
            ),
            key=lambda c: c["created_at"],
        )
        for c in takewhile(lambda c: projected > EVICT_TO_BYTES, candidates):
            if c["id"] in deletions:
                continue
            deletions[c["id"]] = (c, "budget eviction")
            evicted.append(c)
            projected -= c["size_in_bytes"]
    return projected, evicted


def main() -> None:
    caches = fetch_all_caches()
    now = datetime.now(timezone.utc)
    print_budget_report(caches)

    deletions = plan_rule_deletions(caches, now)
    projected, evicted = plan_budget_eviction(caches, deletions)
    evicted_ids = {c["id"] for c in evicted}

    warn_pct = WARN_BYTES / BUDGET_BYTES * 100
    evict_pct = EVICT_AT_BYTES / BUDGET_BYTES * 100
    if projected >= WARN_BYTES:
        print(
            f"::warning::cache budget projected at {projected / 1e9:.2f} GB"
            f" after cleanup (>= {warn_pct:.0f}% of {BUDGET_BYTES / 1e9:.2f} GB)"
        )
    unsalvageable = projected >= EVICT_AT_BYTES
    if unsalvageable:
        print(
            f"::error::cache budget unsalvageable: projected {projected / 1e9:.2f} GB"
            f" stays >= {evict_pct:.0f}% after eviction — protected entries fill the budget"
        )

    for c, reason in sorted(deletions.values(), key=lambda item: item[0]["key"]):
        if c["id"] in evicted_ids:
            print(
                f"EVICT [budget]: {c['key'][:60]}"
                f" ({c['size_in_bytes'] / 1e6:.0f} MB, {age_days(c, now):.0f}d old) [{c['ref']}]"
            )
            continue
        print(
            f"DELETE [{reason}]: {c['key'][:60]} ({c['size_in_bytes'] / 1e6:.0f} MB) [{c['ref']}]"
        )

    freed = sum(c["size_in_bytes"] for c, _ in deletions.values())
    print(
        f"=== {len(caches)} caches, deleting {len(deletions)} ({freed / 1e9:.2f} GB),"
        f" projected after: {projected / 1e9:.2f} GB ==="
    )

    if DRY_RUN:
        print("=== DRY RUN: nothing deleted ===")
        return

    failed = 0
    skipped = 0
    for c, _ in deletions.values():
        result = subprocess.run(
            ["gh", "cache", "delete", str(c["id"])], capture_output=True, text=True
        )
        if result.returncode == 0:
            continue
        # A parallel PR-close job may have deleted the same cache:
        # already-gone means the goal is reached, so only real
        # API failures (auth/5xx/throttle) count as failed. gh's
        # message for an already-deleted id is "Could not find a
        # cache matching <id> ..." (exit 1, no HTTP status text).
        stderr = result.stderr or ""
        lower = stderr.lower()
        if any(
            mark in lower for mark in ("could not find a cache", "404", "not found")
        ):
            skipped += 1
            print(f"SKIP already-gone: {c['key'][:60]}")
        else:
            failed += 1
            print(
                f"WARNING: failed to delete cache {c['id']} ({c['key'][:60]}): {stderr}"
            )
    print(
        f"=== Cleanup complete: {len(deletions) - failed - skipped} deleted,"
        f" {skipped} already-gone, {failed} failed ==="
    )
    if failed or unsalvageable:
        sys.exit(1)


if __name__ == "__main__":
    main()
