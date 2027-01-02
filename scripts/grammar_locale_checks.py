"""Sub-objects of one locale entry: nuances, warnings, related patterns.

Shape checks that do not depend on other rules: a nuance needs a
mistake pair or a note, warnings are non-empty strings, and a related
pattern names a ULID with a known relation. Whether the target rule
exists is a corpus-wide question (grammar_corpus_validation).
"""

from __future__ import annotations

import re

from grammar_validation_report import Report

RELATIONS = {"pair", "contrast", "derived"}
NUANCE_TAGS = {"register", "variation", "collocation", "formality", "other"}


def validate_nuances(nuances: object, loc: str, report: Report) -> None:
    if not isinstance(nuances, dict):
        report.error(loc, "nuances must be an object {common_mistakes, notes}")
        return
    mistakes = nuances.get("common_mistakes", [])
    notes = nuances.get("notes", [])
    if not isinstance(mistakes, list) or not isinstance(notes, list):
        report.error(loc, "nuances.common_mistakes/notes must be arrays")
        return
    for m in mistakes:
        if not isinstance(m, dict):
            report.error(loc, f"common_mistake must be object, got {m!r}")
            continue
        wrong, correct, note = m.get("wrong"), m.get("correct"), m.get("note")
        if not isinstance(wrong, str) or not wrong.strip():
            report.error(loc, f"common_mistake.wrong missing: {m!r}")
        if not isinstance(correct, str) or not correct.strip():
            report.error(loc, f"common_mistake.correct missing: {m!r}")
        if note is not None and not isinstance(note, str):
            report.error(loc, f"common_mistake.note must be string: {m!r}")
    for n in notes:
        if (
            not isinstance(n, dict)
            or not isinstance(n.get("text"), str)
            or not n["text"].strip()
        ):
            report.error(
                loc, f"note must be {{tag, text}} with non-empty text, got {n!r}"
            )
        elif n.get("tag") not in NUANCE_TAGS:
            report.error(
                loc, f"note.tag must be one of {sorted(NUANCE_TAGS)}, got {n!r}"
            )
    if not mistakes and not notes:
        # Hollow legacy rules are filled in a dedicated content pass; the
        # validator tracks them as warnings so a pure schema conversion can
        # stay green while content debt remains visible.
        report.warn(loc, "nuances is empty (legacy hollow rule, content pass pending)")


def validate_warnings(warnings: object, loc: str, report: Report) -> None:
    if warnings is None:
        return
    if not isinstance(warnings, list) or any(
        not isinstance(w, str) or not w.strip() for w in warnings
    ):
        report.error(loc, "warnings must be a list of non-empty strings")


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
