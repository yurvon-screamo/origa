"""Tile framing of a stroke: geometry of SVG path data.

path_points reads the commands KanjiVG writes (M, L, C, S, Q, H, V, Z,
absolute and relative) into vertices and curve controls; a point of a
curve bounds it no worse than its polygon, since a cubic stays inside
the convex hull of its four points. bbox is the frame of a tile's
strokes on the 109x109 canvas, rounded to 0.1.

The geometry lives here, apart from the KanjiVG tree cutting and the
dictionary assembly, so the path maths has one place to change.
"""

from __future__ import annotations

import re


def _numbers(d: str) -> list[float]:
    """Numeric arguments of one SVG command chunk, signs included."""
    return [float(n) for n in re.findall(r"-?\d*\.?\d+(?:[eE]-?\d+)?", d)]


# Arguments per step for the commands KanjiVG writes; H and V take one.
_STEP_OF = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4}


def _tokens(d: str) -> list[tuple[str, list[float]]]:
    """`(command, args) pairs of a path, in reading order."""
    tokens: list[tuple[str, list[float]]] = []
    current = ""
    buf = ""
    for ch in d:
        if ch.isalpha():
            if current:
                tokens.append((current, _numbers(buf)))
            current, buf = ch, ""
        else:
            buf += ch
    if current:
        tokens.append((current, _numbers(buf)))
    return tokens


def path_points(d: str) -> list[tuple[float, float]]:
    """Vertices and curve controls of one stroke ``d``: M, L, C, S, Q, H, V, Z.

    A point of a curve (control or end) bounds the curve no worse than its
    polygon: a cubic stays inside the convex hull of its four points.
    """
    points: list[tuple[float, float]] = []
    tokens = _tokens(d)
    x = y = 0.0
    for command, args in tokens:
        upper = command.upper()
        if upper == "Z":
            points.append((x, y))
            continue
        step = _STEP_OF[upper]
        for start in range(0, len(args) - step + 1, step):
            chunk = args[start : start + step]
            if command.islower():  # relative form: offsets from the current point
                if upper == "H":
                    chunk = [x + chunk[0]]
                elif upper == "V":
                    chunk = [y + chunk[0]]
                else:
                    chunk = [v + (x if k % 2 == 0 else y) for k, v in enumerate(chunk)]
            if upper == "H":
                x = chunk[0]
            elif upper == "V":
                y = chunk[0]
            else:
                points.extend(zip(chunk[0::2], chunk[1::2]))
                x, y = points[-1]
                continue
            points.append((x, y))
    return points


def bbox(strokes: list[str]) -> list[float]:
    """Tile frame ``[x, y, w, h]`` on the 109×109 canvas, rounded to 0.1."""
    xs: list[float] = []
    ys: list[float] = []
    for d in strokes:
        for px, py in path_points(d):
            xs.append(px)
            ys.append(py)
    x0, y0, x1, y1 = min(xs), min(ys), max(xs), max(ys)
    return [round(x0, 1), round(y0, 1), round(x1 - x0, 1), round(y1 - y0, 1)]
