"""Part of _validate_grammar_v3_a.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations

NUANCE_TAGS = {"register", "variation", "collocation", "formality", "other"}


class Report:
    def __init__(self) -> None:
        self.errors: list[str] = []
        self.warnings: list[str] = []

    def error(self, where: str, message: str) -> None:
        self.errors.append(f"ERROR {where}: {message}")

    def warn(self, where: str, message: str) -> None:
        self.warnings.append(f"WARN  {where}: {message}")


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
