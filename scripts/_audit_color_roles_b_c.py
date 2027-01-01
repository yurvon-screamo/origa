"""Part of _audit_color_roles_b.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import shutil

LOW_CONFIDENCE_DELTA3_PCT = 70.0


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


def find_tool() -> str:
    for candidate in ("magick", "convert"):
        path = shutil.which(candidate)
        if path:
            return path
    raise SystemExit(
        "ImageMagick not found: install `magick` (IM7) or `convert` (IM6); "
        "the audit does not guess with silent zeroes"
    )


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
