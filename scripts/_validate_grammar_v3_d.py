"""Part of validate_grammar_v3.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _validate_grammar_v3_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    NUANCE_TAGS,  # noqa: F401
    Report,  # noqa: F401
    validate_nuances,  # noqa: F401
)

BOLD_LEAD_GLUED_RE = re.compile(
    r"^[ \t]*\*\*(?=[^*\r\n]*\S)([^*\r\n]+)\*\*\r?\n(?=[ \t]*\S)",
    re.MULTILINE,
)


def validate_bold_leads(explanation: object, loc: str, report: Report) -> None:
    if not isinstance(explanation, str):
        return  # non-string is already an ERROR in the required-fields loop
    for match in BOLD_LEAD_GLUED_RE.finditer(explanation):
        lead = match.group(1)
        if not lead.strip():
            continue
        report.error(
            loc,
            f"bold lead {lead!r} in 'explanation' is glued to the following "
            f"text by a single newline - separate it with a blank line (#2585)",
        )
