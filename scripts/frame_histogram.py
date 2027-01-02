"""RGB histogram of a PNG frame through ImageMagick.

Finds `magick` (IM7) or `convert` (IM6) and parses the `histogram:info:`
output into `[(rgb, count)]`. A missing tool or a failed run is a loud
error: the audit does not guess with silent zeroes.
"""

from __future__ import annotations

import re
import shutil
import subprocess
from pathlib import Path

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
