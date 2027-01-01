"""Part of _validate_grammar_v3_c.py, extracted without behavior change (uwuwu#3493)."""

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

RELATIONS = {"pair", "contrast", "derived"}


def validate_related_patterns(related: object, loc: str, report: Report) -> None:
    # Referential integrity is checked corpus-wide after all ids are collected.
    if related is None:
        return
    if not isinstance(related, list):
        report.error(loc, "related_patterns must be an array")
        return
    for entry in related:
        if not isinstance(entry, dict):
            report.error(loc, f"related_patterns entry must be object: {entry!r}")
            continue
        rid = entry.get("rule_id")
        if not isinstance(rid, str) or not re.fullmatch(r"[0-9A-HJKMNP-TV-Z]{26}", rid):
            report.error(loc, f"related_patterns.rule_id invalid: {rid!r}")
        if entry.get("relation") is not None and entry["relation"] not in RELATIONS:
            report.error(loc, f"related_patterns.relation invalid: {entry!r}")
        note = entry.get("note")
        if note is not None and not isinstance(note, str):
            report.error(loc, f"related_patterns.note must be string: {entry!r}")


def entry_self_reference(rid: str, related: object) -> bool:
    if not isinstance(related, list):
        return False
    return any(isinstance(e, dict) and e.get("rule_id") == rid for e in related)
