"""Part of _store_screenshots_contract.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
from pathlib import Path
from typing import Final, Iterable
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _store_screenshots_contract_h import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    legacy_shas,  # noqa: F401
    _frame_paths,  # noqa: F401
    _base_moved_paths,  # noqa: F401
    _deletion_issues,  # noqa: F401
    _frame_carriers,  # noqa: F401
    _slotless_unchanged_issues,  # noqa: F401
    _slotless_frame_issues,  # noqa: F401
    _cached_text,  # noqa: F401
)
from _store_screenshots_contract_i import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _slot_issues,  # noqa: F401
    _unverified_slot_issues,  # noqa: F401
    _reference_moved_paths,  # noqa: F401
    _expand_spec,  # noqa: F401
)

END2END_CATALOG: Final[str] = "end2end/shots/inventory.generated.ts"

SCENARIOS_DIR: Final[str] = "end2end/shots/scenarios"

PRESETS_DIR: Final[str] = "end2end/shots/presets"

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


def preset_relpath(preset: str) -> str:
    return f"{PRESETS_DIR}/{preset}.ts"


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
