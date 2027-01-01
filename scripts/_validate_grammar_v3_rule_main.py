"""validate_rule, extracted without behavior change (uwuwu#3493)."""

import _grammar_title
from _validate_grammar_v3_rule_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_0,  # noqa: F401
)
from _validate_grammar_v3_rule_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_2,  # noqa: F401
    LANGS,  # noqa: F401
)
from _validate_grammar_v3_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    NUANCE_TAGS,  # noqa: F401
    Report,  # noqa: F401
    validate_nuances,  # noqa: F401
)
from _validate_grammar_v3_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    EMOJI_RE,  # noqa: F401
    ALLOWED_NON_JIS,  # noqa: F401
    is_jis_or_allowed,  # noqa: F401
    lint_text_fields,  # noqa: F401
    is_cjk_ideograph,  # noqa: F401
)
from _validate_grammar_v3_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    RELATIONS,  # noqa: F401
    validate_warnings,  # noqa: F401
    validate_related_patterns,  # noqa: F401
    entry_self_reference,  # noqa: F401
)
from _validate_grammar_v3_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    BOLD_LEAD_GLUED_RE,  # noqa: F401
    validate_bold_leads,  # noqa: F401
)

REQUIRED_TEXT_FIELDS = (
    "title",
    "short_description",
    "explanation",
    "how_to_form",
    "examples",
    "pro_tip",
)


def validate_rule(
    rule: dict, idx: int, rule_ids: set[str], report: Report, required_langs: set[str]
) -> None:
    (content, where) = _validate_rule_part_0(idx, report, rule, rule_ids)
    if not isinstance(content, dict) or not content:
        report.error(where, f"content must be a non-empty object, got {content!r}")
        return
    (missing, unknown) = _validate_rule_part_2(content, report, required_langs, where)
    if missing or unknown:
        return

    for lang, c in content.items():
        loc = f"{where}/{lang}"
        if not isinstance(c, dict):
            report.error(loc, "content entry must be an object")
            continue
        for field in REQUIRED_TEXT_FIELDS:
            value = c.get(field)
            if not isinstance(value, str):
                report.error(loc, f"missing/non-string field {field!r}")
            elif not value.strip() and field != "pro_tip":
                report.warn(loc, f"empty field {field!r}")
            elif not value.strip() and field == "pro_tip":
                pass  # pro_tip is optional in practice (legacy hollow rules)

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

        validate_nuances(c.get("nuances"), loc, report)
        validate_warnings(c.get("warnings"), loc, report)
        validate_bold_leads(c.get("explanation"), loc, report)
        validate_related_patterns(c.get("related_patterns"), loc, report)
        lint_text_fields(c, loc, report)
