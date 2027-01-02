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

# Closed classifier set: 16 distinct hex values from the role table.
# name, hex, role. border-dark duplicates fg-black #1a1915 and is not listed.
TOKENS: tuple[tuple[str, str, str], ...] = (
    ("bg-paper", "#fdfbf7", "dominant"),
    ("bg-cream", "#f7f4ee", "secondary"),
    ("bg-warm", "#f0ebe1", "secondary"),
    ("bg-aged", "#ede8dd", "secondary"),
    ("token-highlight", "#d2d5c3", "secondary"),
    ("accent-olive", "#3d4535", "accent"),
    ("accent-terracotta", "#a65d3f", "accent"),
    ("accent-gold", "#8b7355", "accent"),
    ("accent-sage", "#6b7b5e", "accent"),
    ("success", "#4a6b4a", "state"),
    ("warning", "#a67c3f", "state"),
    ("error", "#8b4545", "state"),
    ("fg-black", "#1a1915", "dark"),
    ("fg-muted", "#6b665a", "dark"),
    ("fg-light", "#9a9590", "dark"),
    ("border-light", "#d4cfc3", "dark"),
)
ROLES = ("dominant", "secondary", "accent", "state", "dark")
ACCENT_TOKENS = tuple(name for name, _, role in TOKENS if role == "accent")
TOKEN_RGB = {
    name: tuple(int(hexv[i : i + 2], 16) for i in (1, 3, 5)) for name, hexv, _ in TOKENS
}
TOKEN_ROLE = {name: role for name, _, role in TOKENS}
DELTA_TOLERANCE = 3.0
LOW_CONFIDENCE_DELTA3_PCT = 70.0

_HIST_RE = re.compile(
    r"^\s*([\d,]+):\s*\((\d+),(\d+),(\d+)(?:,[^)]*)?\)\s*#([0-9A-Fa-f]{6,8})"
)


def nearest_token(rgb: tuple[int, int, int]) -> tuple[str, float]:
    best_name = ""
    best_dist = float("inf")
    for name, trgb in TOKEN_RGB.items():
        dist = sum((a - b) ** 2 for a, b in zip(rgb, trgb)) ** 0.5
        if dist < best_dist:
            best_name, best_dist = name, dist
    return best_name, best_dist


def pct(part: float, whole: float) -> float:
    return round(100.0 * part / whole, 4) if whole else 0.0


def classify_histogram(
    entries: list[tuple[tuple[int, int, int], int]],
) -> dict:
    """Aggregate a [(rgb, count)] histogram into per-token and per-role shares."""
    total = sum(count for _, count in entries)
    if not total:
        raise ValueError("empty histogram")
    token_counts = {name: 0 for name in TOKEN_RGB}
    exact_counts = {role: 0 for role in ROLES}
    exact_total = 0
    delta3_total = 0
    for rgb, count in entries:
        name, dist = nearest_token(rgb)
        token_counts[name] += count
        if dist == 0.0:
            exact_total += count
            exact_counts[TOKEN_ROLE[name]] += count
        if dist <= DELTA_TOLERANCE:
            delta3_total += count

    role_counts = {role: 0 for role in ROLES}
    for name, count in token_counts.items():
        role_counts[TOKEN_ROLE[name]] += count
    surfaces = role_counts["dominant"] + role_counts["secondary"]
    accent = role_counts["accent"]

    metrics = {
        "total_pixels": total,
        "token_pct": {name: pct(c, total) for name, c in token_counts.items()},
        "role_pct": {role: pct(c, total) for role, c in role_counts.items()},
        "surfaces_pct": pct(surfaces, total),
        "paper_within_surfaces_pct": pct(role_counts["dominant"], surfaces),
        "secondary_within_surfaces_pct": pct(role_counts["secondary"], surfaces),
        "accent_by_token_pct": {
            name: pct(token_counts[name], total) for name in ACCENT_TOKENS
        },
        "exact_role_pct": {role: pct(c, total) for role, c in exact_counts.items()},
        "exact_pct": pct(exact_total, total),
        "delta3_pct": pct(delta3_total, total),
        "accent_exact_share_of_accent": pct(exact_counts["accent"], accent),
    }
    metrics["flags"] = compute_flags(metrics)
    return metrics


def compute_flags(m: dict) -> list[str]:
    flags: list[str] = []
    if m["role_pct"]["accent"] > 10.0:
        flags.append("V1")
    if m["surfaces_pct"] > 0:
        if m["paper_within_surfaces_pct"] < 60.0:
            flags.append("V2")
        if m["secondary_within_surfaces_pct"] >= m["paper_within_surfaces_pct"]:
            flags.append("V3")
    accents = sorted(m["accent_by_token_pct"].values(), reverse=True)
    if len(accents) >= 2 and accents[1] >= 2.0 and accents[0] < 2.0 * accents[1]:
        flags.append("V4")
    if m["delta3_pct"] < LOW_CONFIDENCE_DELTA3_PCT:
        flags.append("LOW_CONFIDENCE")
    return flags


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


def find_tool() -> str:
    for candidate in ("magick", "convert"):
        path = shutil.which(candidate)
        if path:
            return path
    raise SystemExit(
        "ImageMagick not found: install `magick` (IM7) or `convert` (IM6); "
        "the audit does not guess with silent zeroes"
    )


def tool_version(tool: str) -> str:
    out = subprocess.run(
        [tool, "-version"], capture_output=True, text=True, check=True
    ).stdout
    return out.splitlines()[0].strip() if out.splitlines() else "unknown"


def histogram_entries(png: Path, tool: str) -> list[tuple[tuple[int, int, int], int]]:
    proc = subprocess.run(
        [tool, str(png), "-format", "%c", "histogram:info:"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise SystemExit(f"{tool} failed on {png}: {proc.stderr.strip()[:300]}")
    return parse_histogram_output(proc.stdout)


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
