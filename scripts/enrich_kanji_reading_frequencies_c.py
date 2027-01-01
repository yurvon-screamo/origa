"""Part of enrich_kanji_reading_frequencies.py, extracted without behavior change (uwuwu#3493)."""

import re

_FREQ_BLOCK_RE = re.compile(r'"reading_frequencies":\s*\{[^}]*\}', re.DOTALL)


def _collapse_frequency_blocks(json_str: str) -> str:
    """Inline each `reading_frequencies: { ... }` block to a single line."""

    def _collapse(match: re.Match[str]) -> str:
        block = match.group(0)
        pairs = re.findall(r'"([^"]+)":\s*(\d+)', block)
        body = ", ".join(f'"{k}": {v}' for k, v in pairs)
        return f'"reading_frequencies": {{ {body} }}'

    return _FREQ_BLOCK_RE.sub(_collapse, json_str)
