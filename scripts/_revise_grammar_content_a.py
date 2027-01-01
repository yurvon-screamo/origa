"""Part of revise_grammar_content.py, extracted without behavior change (uwuwu#3493)."""

import re

CONTENT_FIELDS = (
    "short_description",
    "explanation",
    "how_to_form",
    "examples",
    "nuances",
    "pro_tip",
)

LOCALES = ("English", "Russian")

MIN_EXAMPLES = 3


def validate_revision(rev: dict) -> list[str]:
    errors = []
    for loc in rev:
        if loc not in LOCALES:
            errors.append(f"unknown locale {loc!r}")
            continue
        for field, value in rev[loc].items():
            if field not in CONTENT_FIELDS:
                errors.append(f"{loc}.{field}: immutable/unknown field")
                continue
            if field == "nuances":
                if not isinstance(value, dict):
                    errors.append(f"{loc}.nuances: must be an object")
                else:
                    for key in ("common_mistakes", "notes"):
                        seq = value.get(key, [])
                        if not isinstance(seq, list) or any(
                            not isinstance(x, str) or not x.strip() for x in seq
                        ):
                            errors.append(f"{loc}.nuances.{key}: must be string list")
                continue
            if not isinstance(value, str) or not value.strip():
                errors.append(f"{loc}.{field}: empty")
            elif field in (
                "short_description",
                "explanation",
                "how_to_form",
                "examples",
            ):
                if len(value.strip()) < 60:
                    errors.append(
                        f"{loc}.{field}: too thin ({len(value.strip())} chars)"
                    )
        if "English" in rev and "examples" in rev.get("English", {}):
            jp_lines = [
                line
                for line in rev["English"]["examples"].split("\n")
                if re.search(r"[ぁ-ヿ]", line)
            ]
            if len(jp_lines) < MIN_EXAMPLES:
                errors.append(
                    f"English.examples: {len(jp_lines)} JP lines, need >= {MIN_EXAMPLES}"
                )
    return errors
