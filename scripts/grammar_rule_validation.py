"""Structure of one grammar rule (schema v3): identity, locales, fields.

validate_rule walks a rule in file order: ULID validity and uniqueness,
level, keywords, the locale set, then per locale the required text
fields, the title lint, the pattern-vs-title drift check, and the
sub-object checks (grammar_locale_checks) plus text lint
(grammar_text_lint). Message wording and order are the validator's
output contract.
"""

from __future__ import annotations

import re

import _grammar_title
from grammar_locale_checks import (
    validate_nuances,
    validate_related_patterns,
    validate_warnings,
)
from grammar_text_lint import lint_text_fields, validate_bold_leads
from grammar_validation_report import Report

LEVELS = {"N5", "N4", "N3", "N2", "N1"}
LANGS = {"English", "Russian", "Korean", "Vietnamese"}
# v3 mandates all four locales: the client's locale fallback was removed
# (#503 content pass), so a missing Korean/Vietnamese section would ship
# an empty terminal to those users instead of the old English projection.
REQUIRED_LANGS = {"English", "Russian", "Korean", "Vietnamese"}
REQUIRED_TEXT_FIELDS = (
    "title",
    "short_description",
    "explanation",
    "how_to_form",
    "examples",
    "pro_tip",
)

ULID_RE = re.compile(r"[0-9A-HJKMNP-TV-Z]{26}")


def register_rule_id(rule: dict, idx: int, rule_ids: set[str], report: Report) -> str:
    """Validate the ULID, register it, and return the rule's location label."""
    where = f"rule[{idx}]"
    rule_id = rule.get("rule_id")
    if not isinstance(rule_id, str) or not ULID_RE.fullmatch(rule_id):
        report.error(where, f"invalid ULID rule_id: {rule_id!r}")
    elif rule_id in rule_ids:
        report.error(where, f"duplicate rule_id {rule_id}")
    else:
        rule_ids.add(rule_id)
    return f"{rule_id or where}"


def validate_rule_shape(rule: dict, where: str, report: Report) -> None:
    """Level and keywords of the rule envelope."""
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


def validate_locale_set(
    content: object, where: str, report: Report, required_langs: set[str]
) -> dict | None:
    """The content object and its locale set; None stops the rule here."""
    if not isinstance(content, dict) or not content:
        report.error(where, f"content must be a non-empty object, got {content!r}")
        return None
    missing = required_langs - set(content.keys())
    unknown = set(content.keys()) - LANGS
    if missing:
        report.error(where, f"content is missing required {sorted(missing)}")
    if unknown:
        report.error(where, f"content has unknown languages {sorted(unknown)}")
    if missing or unknown:
        return None
    return content


def validate_required_fields(c: dict, loc: str, report: Report) -> None:
    """Presence and emptiness of the required text fields of one locale."""
    for field in REQUIRED_TEXT_FIELDS:
        value = c.get(field)
        if not isinstance(value, str):
            report.error(loc, f"missing/non-string field {field!r}")
        elif not value.strip() and field != "pro_tip":
            report.warn(loc, f"empty field {field!r}")
        elif not value.strip() and field == "pro_tip":
            pass  # pro_tip is optional in practice (legacy hollow rules)


def check_title_and_pattern(c: dict, lang: str, loc: str, report: Report) -> None:
    """Title lint, and `pattern` must equal the title minus qualifiers."""
    title = c.get("title", "")
    if isinstance(title, str) and not title.strip():
        report.error(loc, "empty title")

    if isinstance(title, str) and title.strip():
        for level_name, message in _grammar_title.title_lint_messages(title, lang):
            if level_name == "error":
                report.error(loc, f"title: {message}")
            else:
                report.warn(loc, f"title: {message}")

    # `pattern` (schema #503 UX): when present it must be the title
    # with exactly the trailing qualifier groups removed — the two
    # fields must not drift apart.
    pattern = c.get("pattern")
    if isinstance(pattern, str):
        if not pattern.strip():
            report.error(loc, "empty pattern")
        elif isinstance(title, str) and title.strip():
            expected = _grammar_title.strip_trailing_qualifiers(title)
            if pattern != expected:
                report.error(
                    loc,
                    f"pattern {pattern!r} != title minus trailing qualifiers {expected!r}",
                )


def validate_locale_entry(lang: str, c: object, where: str, report: Report) -> None:
    """Every per-locale check of one content entry, in report order."""
    loc = f"{where}/{lang}"
    if not isinstance(c, dict):
        report.error(loc, "content entry must be an object")
        return
    validate_required_fields(c, loc, report)
    check_title_and_pattern(c, lang, loc, report)
    validate_nuances(c.get("nuances"), loc, report)
    validate_warnings(c.get("warnings"), loc, report)
    validate_bold_leads(c.get("explanation"), loc, report)
    validate_related_patterns(c.get("related_patterns"), loc, report)
    lint_text_fields(c, loc, report)


def validate_rule(
    rule: dict, idx: int, rule_ids: set[str], report: Report, required_langs: set[str]
) -> None:
    where = register_rule_id(rule, idx, rule_ids, report)
    validate_rule_shape(rule, where, report)
    content = validate_locale_set(rule.get("content"), where, report, required_langs)
    if content is None:
        return
    for lang, c in content.items():
        validate_locale_entry(lang, c, where, report)
