"""Part of audit_color_roles.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_color_roles_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    aggregate,  # noqa: F401
    _viewport_heights,  # noqa: F401
)


def _scenario_routes(doc_dir: Path) -> dict[str, str]:
    """Scenario id -> route from documentation/inventory.toml (loud if absent)."""
    import re

    inventory = doc_dir / "inventory.toml"
    if not inventory.is_file():
        raise SystemExit(f"inventory.toml not found: {inventory}")
    text = inventory.read_text(encoding="utf-8")
    # The last scenario block runs into [[states]]; bound it there so a
    # routeless scenario cannot borrow a state's route line (review Low).
    scenarios_text = text.split("[[states]]", 1)[0]
    routes: dict[str, str] = {}
    for block in re.split(r"\[\[scenarios\]\]", scenarios_text)[1:]:
        sid = re.search(r'^id = "([^"]+)"', block, re.M)
        if not sid:
            raise SystemExit("inventory.toml: a [[scenarios]] block without id")
        route = re.search(r'^route = "([^"]*)"', block, re.M)
        routes[sid.group(1)] = route.group(1) if route else ""
    if not routes:
        raise SystemExit(f"no scenarios parsed from {inventory}")
    return routes
