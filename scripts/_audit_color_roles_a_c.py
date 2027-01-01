"""Part of _audit_color_roles_a.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import re
import statistics
from pathlib import Path

def aggregate(frames: list[dict]) -> dict:
    """Aggregates over viewport frames with confident classification only."""
    kept = [
        f for f in frames if not f["fullPage"] and "LOW_CONFIDENCE" not in f["flags"]
    ]
    out: dict = {"frames_included": len(kept)}
    for viewport in ("desktop", "mobile"):
        subset = [f for f in kept if f["viewport"] == viewport]
        out[viewport] = {
            "frames": len(subset),
            "median_accent_pct": (
                round(statistics.median(f["role_pct"]["accent"] for f in subset), 4)
                if subset
                else None
            ),
            "median_paper_within_surfaces_pct": (
                round(
                    statistics.median(f["paper_within_surfaces_pct"] for f in subset),
                    4,
                )
                if subset
                else None
            ),
            "flag_counts": {
                flag: sum(1 for f in subset if flag in f["flags"])
                for flag in ("V1", "V2", "V3", "V4")
            },
        }
    return out

def _viewport_heights(doc_dir: Path) -> dict[str, int]:
    """Viewport heights parsed from shots/viewports.ts — the single source.

    A missing or unparseable declaration is a loud error, never a guessed
    default: fullPage classification silently wrong is the failure this
    audit exists to prevent.
    """
    import re

    viewports_ts = doc_dir.parent / "shots" / "viewports.ts"
    if not viewports_ts.is_file():
        raise SystemExit(f"viewports.ts not found: {viewports_ts}")
    text = viewports_ts.read_text(encoding="utf-8")
    heights = {
        (quoted or bare): int(height)
        for quoted, bare, height in re.findall(
            r'(?:"([\w-]+)"|(\w[\w-]*))\s*:\s*\{[^}]*height:\s*(\d+)', text
        )
    }
    if not heights:
        raise SystemExit(f"no viewport heights parsed from {viewports_ts}")
    return heights
