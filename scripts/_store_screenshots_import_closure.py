"""Import closure of a scenario's capture inputs in one git tree.

Starts are the shared harness files plus the scenario (and its preset);
relative imports expand transitively, directory barrels and test files
are leaves, and the generated catalog is never a start (it is a pure
projection of inventory.toml, uwuwu#3134).
"""

from __future__ import annotations

import posixpath
import re
from pathlib import Path
from typing import Final, Iterable

from _store_screenshots_descriptor import END2END_CATALOG, preset_relpath
from _store_screenshots_git import git_show_text

# Shared harness files every capture runs through, re-derived on the tree
# after #2182 (capture-selective.ts and proof.ts included).
# inventory.generated.ts is NOT a start: it is a pure projection of
# inventory.toml (still a carrier) through gen-inventory.ts (still a
# start), so its content is already determined by two carriers. Counting
# it forced a recapture on every regeneration (uwuwu#3134, spike #3077).
SHOTS_CLI: Final[str] = "end2end/scripts/shots.ts"
SCENARIOS_DIR: Final[str] = "end2end/shots/scenarios"
PRESETS_DIR: Final[str] = "end2end/shots/presets"
SHARED_INPUTS: Final[tuple[str, ...]] = (
    "end2end/shots/inventory-toml.ts",
    "end2end/documentation/inventory.toml",
    "end2end/scripts/gen-inventory.ts",
    "end2end/shots/scenario.ts",
    "end2end/shots/types.ts",
    "end2end/shots/pin.ts",
    "end2end/shots/viewports.ts",
    "end2end/shots/config.ts",
    "end2end/shots/bundle.ts",
    "end2end/shots/capture.ts",
    "end2end/shots/capture-selective.ts",
    "end2end/shots/proof.ts",
    "end2end/shots/runner.ts",
    "end2end/shots/session.ts",
    "end2end/shots/seed.ts",
    "end2end/shots/manifest.ts",
    "end2end/shots/frames.ts",
    "end2end/shots/preflight.ts",
)
# Barrels are closure leaves: following their imports would pull every
# scenario and preset into every slot, voiding the per-scenario cost bound.
# `end2end/pages/index.ts` is NOT a leaf: directory imports (`../pages`)
# reach page objects only through its re-exports, so they expand.
BARREL_LEAVES: Final[frozenset[str]] = frozenset(
    {
        f"{SCENARIOS_DIR}/index.ts",
        f"{PRESETS_DIR}/index.ts",
        f"{PRESETS_DIR}/registry.ts",
    }
)
IMPORT_RE: Final[re.Pattern[str]] = re.compile(
    r"""(?:\bfrom\s+|\bimport\s+)["']([^"']+)["']"""
)


def _resolve_candidates(importer: str, spec: str) -> list[str]:
    """Relative spec to candidate paths in resolution order.

    A file spec resolves to itself; an extensionless spec tries the sibling
    file first (`./x.page` → `x.page.ts`), then the directory barrel
    (`../pages` → `pages/index.ts`, whose re-exports the closure expands).
    """
    if not spec.startswith("."):
        return []
    base = posixpath.normpath(posixpath.join(posixpath.dirname(importer), spec))
    if base == ".." or base.startswith("../"):
        return []
    if base.endswith((".ts", ".tsx", ".js", ".json")):
        return [base]
    return [f"{base}.ts", f"{base}/index.ts"]


def _cached_text(root: Path, ref: str, path: str, cache: dict) -> str | None:
    key = (ref, path)
    if key not in cache:
        cache[key] = git_show_text(root, ref, path)
    return cache[key]


def _expand_spec(
    root: Path,
    ref: str,
    importer: str,
    spec: str,
    state: dict,
) -> None:
    """Push the first present resolution candidate of one import spec."""
    for target in _resolve_candidates(importer, spec):
        if target.endswith(".test.ts") or target in state["seen"]:
            continue
        if _cached_text(root, ref, target, state["cache"]) is not None:
            state["stack"].append(target)
            return


def _import_closure(
    root: Path, ref: str, starts: Iterable[str], cache: dict
) -> set[str]:
    """Transitive relative imports from the start set in one tree."""
    state: dict = {"cache": cache, "seen": set(), "stack": list(starts)}
    seen: set[str] = state["seen"]
    stack: list[str] = state["stack"]
    while stack:
        path = stack.pop()
        if path in seen or path.endswith(".test.ts") or path == END2END_CATALOG:
            continue
        text = _cached_text(root, ref, path, cache)
        if text is None:
            continue
        seen.add(path)
        if path in BARREL_LEAVES:
            continue
        for spec in IMPORT_RE.findall(text):
            _expand_spec(root, ref, path, spec, state)
    return seen


def _slot_starts(scenario: str, preset: str | None) -> set[str]:
    starts = set(SHARED_INPUTS)
    starts.add(SHOTS_CLI)
    starts.add(f"{SCENARIOS_DIR}/{scenario}.ts")
    if preset:
        starts.add(preset_relpath(preset))
    return starts
