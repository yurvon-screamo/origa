"""Title/short-description checks of a rule, extracted without behavior change (uwuwu#3493)."""

import _grammar_title


def _check_rule_titles(rid, lang, c, seen_titles, seen_shorts, report):
    title = c.get("title")
    if isinstance(title, str) and title:
        # EN and RU titles of the same rule legitimately coincide;
        # only same-language collisions across different rules count.
        key = _grammar_title.dup_key(title)
        first_rid = seen_titles[lang].get(key)
        if first_rid is not None and first_rid != rid:
            report.error(
                f"{rid}/{lang}",
                f"duplicate title {title!r} (same as rule {first_rid})",
            )
        elif first_rid is None:
            seen_titles[lang][key] = rid

    short = c.get("short_description")
    if isinstance(short, str) and short.strip():
        pattern_key = _grammar_title.normalize_pattern(
            _grammar_title.split_title(title if isinstance(title, str) else "")[
                0
            ]
        )
        short_key = (lang, pattern_key, " ".join(short.split()).casefold())
        seen_shorts.setdefault(short_key, []).append(rid)
