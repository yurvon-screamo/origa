"""Part of audit_color_roles.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_color_roles_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOW_CONFIDENCE_DELTA3_PCT,  # noqa: F401
    pct,  # noqa: F401
    compute_flags,  # noqa: F401
    find_tool,  # noqa: F401
    tool_version,  # noqa: F401
    _row,  # noqa: F401
    render_markdown,  # noqa: F401
)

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


def nearest_token(rgb: tuple[int, int, int]) -> tuple[str, float]:
    best_name = ""
    best_dist = float("inf")
    for name, trgb in TOKEN_RGB.items():
        dist = sum((a - b) ** 2 for a, b in zip(rgb, trgb)) ** 0.5
        if dist < best_dist:
            best_name, best_dist = name, dist
    return best_name, best_dist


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
