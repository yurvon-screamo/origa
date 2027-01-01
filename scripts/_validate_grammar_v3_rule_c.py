"""Part of validate_grammar_v3.py: _validate_rule_part_2, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations

LANGS = {"English", "Russian", "Korean", "Vietnamese"}


def _validate_rule_part_2(content, report, required_langs, where):
    missing = required_langs - set(content.keys())
    unknown = set(content.keys()) - LANGS
    if missing:
        report.error(where, f"content is missing required {sorted(missing)}")
    if unknown:
        report.error(where, f"content has unknown languages {sorted(unknown)}")
    return (missing, unknown)
