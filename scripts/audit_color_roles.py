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
import sys
from pathlib import Path

from color_role_metric import aggregate, classify_histogram
from frame_histogram import find_tool, histogram_entries, tool_version


def _viewport_heights(doc_dir: Path) -> dict[str, int]:
    """Viewport heights parsed from shots/viewports.ts — the single source.

    A missing or unparseable declaration is a loud error, never a guessed
    default: fullPage classification silently wrong is the failure this
    audit exists to prevent.
    """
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


def _scenario_routes(doc_dir: Path) -> dict[str, str]:
    """Scenario id -> route from documentation/inventory.toml (loud if absent)."""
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


def _row(frame: dict) -> str:
    label = f"{frame['scenario']}/{frame['screen']}"
    if frame["fullPage"]:
        label += " [fullPage]"
    role = frame["role_pct"]
    flags = ",".join(frame["flags"]) or "—"
    return (
        f"| {label} | {frame['viewport']} | {frame['locale']} | {frame['route']} "
        f"| {role['dominant']:.2f} | {role['secondary']:.2f} "
        f"| {frame['paper_within_surfaces_pct']:.2f} | {role['accent']:.2f} "
        f"| {frame['accent_exact_share_of_accent']:.2f} "
        f"| {role['state']:.2f} | {role['dark']:.2f} | {frame['exact_pct']:.2f} "
        f"| {frame['delta3_pct']:.2f} | {flags} |"
    )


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
