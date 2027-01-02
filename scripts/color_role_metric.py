"""Color-role metric of a frame: tokens, roles, shares and flags.

A frame is an RGB histogram. Every colour goes to the nearest palette
token by Euclidean RGB distance; the token's role sums into role shares
with explicit denominators, and the 60-30-10 flags (V1..V4,
LOW_CONFIDENCE) are read off those shares. Pure arithmetic, no tools.
"""

from __future__ import annotations

import statistics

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
