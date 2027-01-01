"""Part of validate_grammar_v3.py: _validate_corpus_part_2, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from _validate_grammar_v3_rule_main import validate_rule  # noqa: E402 — extracted (uwuwu#3493)
import _format_map_check
from _validate_grammar_v3_rule_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_2,  # noqa: F401
    LANGS,  # noqa: F401
)


def _validate_corpus_part_2(check_anchors, report, required_langs, rules):
    rule_ids: set[str] = set()
    for idx, rule in enumerate(rules):
        if not isinstance(rule, dict):
            report.error(f"rule[{idx}]", "not an object")
            continue
        validate_rule(rule, idx, rule_ids, report, required_langs)
        if check_anchors:
            _format_map_check.check_rule_format_map(rule, report)
    seen_titles: dict[str, dict[str, str]] = {lang: {} for lang in LANGS}
    seen_shorts: dict[tuple[str, str, str], list[str]] = {}
    return (rule_ids, seen_shorts, seen_titles)
