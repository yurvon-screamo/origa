"""Part of audit_color_roles.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import subprocess
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_color_roles_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOW_CONFIDENCE_DELTA3_PCT,  # noqa: F401
    compute_flags,  # noqa: F401
    find_tool,  # noqa: F401
    _row,  # noqa: F401
)


def pct(part: float, whole: float) -> float:
    return round(100.0 * part / whole, 4) if whole else 0.0


def tool_version(tool: str) -> str:
    out = subprocess.run(
        [tool, "-version"], capture_output=True, text=True, check=True
    ).stdout
    return out.splitlines()[0].strip() if out.splitlines() else "unknown"


def render_markdown(report: dict) -> str:
    lines = [
        "# Color role audit",
        "",
        f"Tool: {report['meta']['tool']} — {report['meta']['tool_version']}",
        f"Frames: {report['meta']['frames']}",
        "",
        "| frame | viewport | locale | route | dominant % | secondary % "
        "| paper within surfaces % | accent % | accent exact share of accent % "
        "| state % | dark % | exact % | delta<=3 % | flags |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    lines += [_row(f) for f in report["frames"]]
    return "\n".join(lines) + "\n"
