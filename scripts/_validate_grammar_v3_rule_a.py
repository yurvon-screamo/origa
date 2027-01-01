"""Part of validate_grammar_v3.py: _validate_rule_part_3, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations

LEVELS = {"N5", "N4", "N3", "N2", "N1"}


def _validate_rule_part_3(report, rule, rule_id, where):
    where = f"{rule_id or where}"
    level = rule.get("level")
    if level not in LEVELS:
        report.error(where, f"invalid level {level!r}")
    keywords = rule.get("keywords")
    if keywords is not None and not (
        isinstance(keywords, list)
        and all(
            isinstance(k, list) and all(isinstance(t, str) for t in k) for k in keywords
        )
    ):
        report.error(where, "keywords must be a list of string lists")
    content = rule.get("content")
    return (content, where)
