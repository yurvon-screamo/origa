#!/usr/bin/env python3
"""Audit UI frame colors against palette roles (60-30-10 operational metric).

For every screenshot in the documentation contour, classify each pixel (via the
ImageMagick histogram) to the nearest palette token by Euclidean RGB
distance and report role shares with explicit denominators:

- shares of all frame pixels: dominant, secondary, accent, state, dark
- within surfaces (dominant + secondary): paper share, secondary share
- exact-token share per role and share within delta<=3 tolerance

Flags: V1 accent > 10% of frame, V2 paper < 60% within surfaces,
V3 secondary >= paper within surfaces, V4 two brand accents each >= 2%
with top1/top2 ratio < 2, LOW_CONFIDENCE when delta<=3 share < 70%.

fullPage frames are measured and labelled but excluded from aggregates;
their shares are not comparable with viewport frames of the same screen.

Media frames outside the token palette (gradients, illustrations) are
excluded from aggregates by construction. This is a documented exception,
not a statistical artefact: owner's decision, origa#2438, branch A
(2026-12-14). LOW_CONFIDENCE (delta<=3 share below 70%) is only the
operational criterion that recognises such frames. This exception imposes
no token discipline on media design.

Usage:
    python3 scripts/audit_color_roles.py --out /tmp/audit.json --md /tmp/audit.md

The contour is mixed-provenance (frames captured on many commits), so meta
deliberately carries no single capture commit: the per-frame ``commit`` field
(from the proof stamp) is the provenance. A missing or empty documentation
directory is a loud error, never a zero-frame report.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_color_roles_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    aggregate,  # noqa: F401
    _viewport_heights,  # noqa: F401
    _scenario_routes,  # noqa: F401
)
from _audit_color_roles_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOW_CONFIDENCE_DELTA3_PCT,  # noqa: F401
    pct,  # noqa: F401
    compute_flags,  # noqa: F401
    find_tool,  # noqa: F401
    tool_version,  # noqa: F401
    _row,  # noqa: F401
    render_markdown,  # noqa: F401
)
from _audit_color_roles_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    TOKENS,  # noqa: F401
    ROLES,  # noqa: F401
    ACCENT_TOKENS,  # noqa: F401
    TOKEN_RGB,  # noqa: F401
    TOKEN_ROLE,  # noqa: F401
    DELTA_TOLERANCE,  # noqa: F401
    nearest_token,  # noqa: F401
    classify_histogram,  # noqa: F401
)


# Closed classifier set: 16 distinct hex values from the role table.
# name, hex, role. border-dark duplicates fg-black #1a1915 and is not listed.

_HIST_RE = re.compile(
    r"^\s*([\d,]+):\s*\((\d+),(\d+),(\d+)(?:,[^)]*)?\)\s*#([0-9A-Fa-f]{6,8})"
)


def parse_histogram_output(text: str) -> list[tuple[tuple[int, int, int], int]]:
    entries = []
    for line in text.splitlines():
        match = _HIST_RE.match(line)
        if not match:
            continue
        count = int(match.group(1).replace(",", ""))
        rgb = (int(match.group(2)), int(match.group(3)), int(match.group(4)))
        entries.append((rgb, count))
    return entries


def histogram_entries(png: Path, tool: str) -> list[tuple[tuple[int, int, int], int]]:
    proc = subprocess.run(
        [tool, str(png), "-format", "%c", "histogram:info:"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise SystemExit(f"{tool} failed on {png}: {proc.stderr.strip()[:300]}")
    return parse_histogram_output(proc.stdout)


def build_report(doc_dir: Path, tool: str) -> dict:
    """Audit every documentation frame under <doc>/features/*/screenshots/.

    Frame facts are derived from the PNG file name (scenario/screen/
    viewport/locale), the proof stamp (commit) and the PNG size (fullPage
    when taller than the viewport) — the JSON registry is gone (uwuwu#1844).
    """
    from _store_screenshots_png import png_size, read_proof

    features_dir = doc_dir / "features"
    if not doc_dir.is_dir() or not features_dir.is_dir():
        raise SystemExit(f"documentation directory not found: {doc_dir}")
    png_paths = sorted(features_dir.glob("*/screenshots/*.png"))
    if not png_paths:
        raise SystemExit(f"documentation contour is empty (no frames): {doc_dir}")
    viewport_heights = _viewport_heights(doc_dir)
    routes = _scenario_routes(doc_dir)
    records = []
    for png in png_paths:
        parts = png.stem.split("--")
        if len(parts) < 4:
            raise SystemExit(
                f"malformed frame name (want scenario--screen--viewport--locale): {png.name}"
            )
        scenario, screen = parts[0], "--".join(parts[1:-2])
        viewport, locale = parts[-2], parts[-1]
        if viewport not in viewport_heights:
            raise SystemExit(
                f"unknown viewport {viewport!r} in {png.name} "
                f"(viewports.ts declares: {', '.join(sorted(viewport_heights))})"
            )
        if scenario not in routes:
            raise SystemExit(
                f"frame {png.name}: scenario {scenario!r} is not in inventory.toml"
            )
        proof = read_proof(png)
        _, height = png_size(png)
        full_page = height > viewport_heights[viewport]
        metrics = classify_histogram(histogram_entries(png, tool))
        records.append(
            {
                "file": png.name,
                "scenario": scenario,
                "screen": screen,
                "viewport": viewport,
                "locale": locale,
                "route": routes[scenario],
                "commit": proof["commit"] if proof else "",
                "fullPage": full_page,
                **metrics,
            }
        )
    return {
        "meta": {
            "tool": Path(tool).name,
            "tool_version": tool_version(tool),
            "frames": len(records),
        },
        "frames": records,
        "aggregates": aggregate(records),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--doc-dir", type=Path, default=Path("end2end/documentation"))
    parser.add_argument("--out", type=Path, default=None, help="JSON output path")
    parser.add_argument("--md", type=Path, default=None, help="markdown output path")
    args = parser.parse_args(argv)

    tool = find_tool()
    report = build_report(args.doc_dir, tool)
    payload = json.dumps(report, ensure_ascii=False, indent=1, sort_keys=True) + "\n"
    if args.out:
        args.out.write_text(payload, encoding="utf-8")
    else:
        sys.stdout.write(payload)
    if args.md:
        args.md.write_text(render_markdown(report), encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
