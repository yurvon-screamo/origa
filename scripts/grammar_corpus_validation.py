"""Corpus-wide integrity of the grammar v3 data (schema v3).

What one rule cannot prove alone: related_patterns targets exist and
never point at the rule itself, titles are unique per language, and
rules sharing a pattern do not share a short_description. The
per-rule pass runs first (grammar_rule_validation); this pass then
walks every locale entry once, in rule order, so findings keep the
corpus order.
"""

from __future__ import annotations

import _format_map_check
import _grammar_title
from grammar_rule_validation import LANGS, validate_rule
from grammar_validation_report import Report


def validate_rules_individually(
    rules: list, report: Report, required_langs: set[str], check_anchors: bool
) -> set[str]:
    """Per-rule checks in file order; returns the collected rule ids."""
    rule_ids: set[str] = set()
    for idx, rule in enumerate(rules):
        if not isinstance(rule, dict):
            report.error(f"rule[{idx}]", "not an object")
            continue
        validate_rule(rule, idx, rule_ids, report, required_langs)
        if check_anchors:
            _format_map_check.check_rule_format_map(rule, report)
    return rule_ids


def entry_self_reference(rid: str, related: object) -> bool:
    if not isinstance(related, list):
        return False
    return any(isinstance(e, dict) and e.get("rule_id") == rid for e in related)


class TitleRegistry:
    """Per-language title ownership while the cross-reference pass runs."""

    def __init__(self) -> None:
        self._seen: dict[str, dict[str, str]] = {lang: {} for lang in LANGS}
        self._shorts: dict[tuple[str, str, str], list[str]] = {}

    def check_title(self, rid: str, lang: str, title: object, report: Report) -> None:
        if not (isinstance(title, str) and title):
            return
        # EN and RU titles of the same rule legitimately coincide;
        # only same-language collisions across different rules count.
        key = _grammar_title.dup_key(title)
        first_rid = self._seen[lang].get(key)
        if first_rid is not None and first_rid != rid:
            report.error(
                f"{rid}/{lang}",
                f"duplicate title {title!r} (same as rule {first_rid})",
            )
        elif first_rid is None:
            self._seen[lang][key] = rid

    def note_short_description(
        self, rid: str, lang: str, title: object, short: object
    ) -> None:
        if not (isinstance(short, str) and short.strip()):
            return
        pattern_key = _grammar_title.normalize_pattern(
            _grammar_title.split_title(title if isinstance(title, str) else "")[0]
        )
        short_key = (lang, pattern_key, " ".join(short.split()).casefold())
        self._shorts.setdefault(short_key, []).append(rid)

    def report_short_collisions(self, report: Report) -> None:
        for (lang, pattern_key, _), rids in self._shorts.items():
            unique_rids = sorted(set(rids))
            if len(unique_rids) > 1:
                for rid in unique_rids:
                    report.error(
                        f"{rid}/{lang}",
                        f"short_description identical across rules sharing pattern "
                        f"{pattern_key!r}: {', '.join(r for r in unique_rids if r != rid)}",
                    )


def check_locale_cross_references(
    rid: str,
    lang: str,
    c: dict,
    rule_ids: set[str],
    titles: TitleRegistry,
    report: Report,
) -> None:
    """Related-pattern targets, self-reference, title and short checks."""
    for entry in c.get("related_patterns") or []:
        target = entry.get("rule_id") if isinstance(entry, dict) else None
        if isinstance(target, str) and target not in rule_ids:
            report.error(
                f"{rid}/{lang}",
                f"related_patterns points to unknown rule_id {target}",
            )
    if entry_self_reference(rid, c.get("related_patterns")):
        report.error(f"{rid}/{lang}", "related_patterns references itself")
    titles.check_title(rid, lang, c.get("title"), report)
    titles.note_short_description(rid, lang, c.get("title"), c.get("short_description"))


def check_cross_references(rules: list, rule_ids: set[str], report: Report) -> None:
    """The corpus-wide pass over every locale entry, in rule order."""
    titles = TitleRegistry()
    for rule in rules:
        if not isinstance(rule, dict):
            continue
        rid = rule.get("rule_id", "?")
        for lang, c in (rule.get("content") or {}).items():
            if not isinstance(c, dict):
                continue
            check_locale_cross_references(rid, lang, c, rule_ids, titles, report)
    titles.report_short_collisions(report)


def validate_corpus(
    data: dict, report: Report, required_langs: set[str], check_anchors: bool = True
) -> None:
    rules = data.get("grammar")
    if not isinstance(rules, list) or not rules:
        report.error("corpus", "grammar must be a non-empty array")
        return
    rule_ids = validate_rules_individually(rules, report, required_langs, check_anchors)
    check_cross_references(rules, rule_ids, report)
