"""Part of _store_screenshots_contract_e.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import posixpath
import re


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


def _resolve_candidates(importer: str, spec: str) -> list[str]:
    """Relative spec to candidate paths in resolution order.

    A file spec resolves to itself; an extensionless spec tries the sibling
    file first (`./x.page` → `x.page.ts`), then the directory barrel
    (`../pages` → `pages/index.ts`, whose re-exports the closure expands).
    """
    if not spec.startswith("."):
        return []
    base = posixpath.normpath(posixpath.join(posixpath.dirname(importer), spec))
    if base == ".." or base.startswith("../"):
        return []
    if base.endswith((".ts", ".tsx", ".js", ".json")):
        return [base]
    return [f"{base}.ts", f"{base}/index.ts"]
