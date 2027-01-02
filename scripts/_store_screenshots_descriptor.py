"""Scenario descriptors: which preset a scenario declares.

Reads the descriptors projection (inventory.generated.ts) by brace
matching one scenario's block — the generated shape and the
hand-written shape both parse (`preset: "x"` / `"preset": "x"`).
"""

from __future__ import annotations

import re
from typing import Final

END2END_CATALOG: Final[str] = "end2end/shots/inventory.generated.ts"
PRESETS_DIR: Final[str] = "end2end/shots/presets"


def _descriptor_block(text: str, scenario: str) -> str | None:
    """The `descriptors` block of one scenario, brace-matched."""
    escaped = re.escape(scenario)
    match = re.search(
        r'(?:^|\n)\s*(?:"' + escaped + r'"|' + escaped + r")\s*:\s*\{",
        text,
    )
    if match is None:
        return None
    depth = 0
    quote: str | None = None
    for index in range(match.end() - 1, len(text)):
        char = text[index]
        if quote is not None:
            if char == quote and text[index - 1] != "\\":
                quote = None
        elif char in "\"'`":
            quote = char
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[match.end() - 1 : index + 1]
    return None


def preset_id(text: str | None, scenario: str) -> str | None:
    """Preset id declared for a scenario in the descriptors text, if any.

    Accepts both the hand-written shape (`preset: "x"`) and the generated
    projection (`"preset": "x"`, uwuwu#1844).
    """
    if text is None:
        return None
    block = _descriptor_block(text, scenario)
    if block is None:
        return None
    match = re.search(r"""["']?preset["']?\s*:\s*["']([^"']+)["']""", block)
    return match.group(1) if match else None


def preset_relpath(preset: str) -> str:
    return f"{PRESETS_DIR}/{preset}.ts"
