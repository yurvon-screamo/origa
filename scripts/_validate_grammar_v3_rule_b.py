"""Part of validate_grammar_v3.py: _validate_rule_part_0, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
from _validate_grammar_v3_rule_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_3,  # noqa: F401
    LEVELS,  # noqa: F401
)


def _validate_rule_part_0(idx, report, rule, rule_ids):
    where = f"rule[{idx}]"
    rule_id = rule.get("rule_id")
    if not isinstance(rule_id, str) or not re.fullmatch(
        r"[0-9A-HJKMNP-TV-Z]{26}", rule_id
    ):
        report.error(where, f"invalid ULID rule_id: {rule_id!r}")
    elif rule_id in rule_ids:
        report.error(where, f"duplicate rule_id {rule_id}")
    else:
        rule_ids.add(rule_id)
    (content, where) = _validate_rule_part_3(report, rule, rule_id, where)
    return (content, where)
