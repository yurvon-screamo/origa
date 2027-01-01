"""Part of _check_lightweight_delta_b.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import ast
import re


def matches_pattern(path: str, pattern: str) -> bool:
    """Picomatch semantics for the patterns used here: * stays in a segment, ** crosses segments."""
    if pattern == "**":
        return True
    segments = pattern.split("/")

    def part(segment: str, terminal: bool = False) -> str:
        if segment == "**":
            return ".*" if terminal else "(?:[^/]+/)*"
        return re.escape(segment).replace(r"\*", "[^/]*")

    regex = ""
    for segment in segments[:-1]:
        regex += part(segment) if segment == "**" else part(segment) + "/"
    return re.fullmatch(regex + part(segments[-1], terminal=True), path) is not None


def imported_names(tree: ast.AST) -> list[str]:
    """Absolute module names an import statement names; relative ones skip."""
    names: list[str] = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.extend(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            names.append(node.module)
    return names
