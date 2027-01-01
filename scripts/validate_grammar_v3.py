#!/usr/bin/env python3
"""Schema v3 validator + slop-linter for Origa grammar data.

Usage:
    python scripts/validate_grammar_v3.py [path]      # default: $ORIGA_CDN_DIR or ~/origa-cdn
    python scripts/validate_grammar_v3.py --json      # machine-readable output

Exit code 0 = valid, 1 = errors found.

Checks (ERROR = blocking):
  structure : schema marker (v3 only), rule shape, required fields,
              ULID validity/uniqueness
  slop      : emoji anywhere (data must be render-neutral), simplified-Chinese
              characters outside JIS X 0213 + allowlist
  format    : examples must be fenced code blocks; how_to_form must contain a
              table or code fence; bold lead in explanation glued to following
              text by a single newline (no blank-line separator)
  integrity : related_patterns.rule_id must resolve inside the corpus;
              relation enum values; nuances must have >=1 mistake or note
  titles    : per-language uniqueness (dup_key preserves qualifiers — see
              _grammar_title), qualifier required for short bare patterns,
              identical short_description across rules sharing a pattern
  locales   : all four languages required (the client's locale fallback is
              gone — a missing section would ship an empty terminal)
  anchors   : format_map chains must produce kana visible in the rule's
              pattern — tripwire for anchor/content drift from the v2→v3
              migration (_format_map_check)

Checks (WARN = non-blocking, tracked for cleanup):
  legacy format anomalies, title style lint (ASCII parens, space before
  paren, qualifier length/senses/JLPT level, localization heuristic),
  empty optional fields.
"""

from __future__ import annotations

import json
import re
import sys
import unicodedata
from pathlib import Path

import _format_map_check
import _grammar_title
from _cdn_corpus import corpus_dir as _corpus_dir
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _validate_grammar_v3_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    NUANCE_TAGS,
    Report,
    validate_nuances,
)
from _validate_grammar_v3_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    EMOJI_RE,
    ALLOWED_NON_JIS,
    is_jis_or_allowed,
    lint_text_fields,
    is_cjk_ideograph,
)
from _validate_grammar_v3_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    RELATIONS,
    validate_warnings,
    validate_related_patterns,
    entry_self_reference,
)
from _validate_grammar_v3_d import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    BOLD_LEAD_GLUED_RE,
    validate_bold_leads,
)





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

# Emoji / slop markers: pictographs, symbols, variation selectors, ZWJ.
# Deliberately broad; arrows (U+2192 →) and CJK punctuation stay allowed.

# Bold lead at the start of a line (leading indent allowed) glued to the
# following text by a single newline instead of a blank-line separator —
# regression guard for the #2585 content pass (its NFT-1). Run-in leads
# ("**Lead**: text", "**Lead:** text") sit on the same line and stay clean,
# as do a blank/whitespace-only separator line and an empty tail.

# Characters outside JIS X 0213 that legitimately appear in grammar content.






def validate_rule(
    rule: dict, idx: int, rule_ids: set[str], report: Report, required_langs: set[str]
) -> None:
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
    if not isinstance(content, dict) or not content:
        report.error(where, f"content must be a non-empty object, got {content!r}")
        return
    missing = required_langs - set(content.keys())
    unknown = set(content.keys()) - LANGS
    if missing:
        report.error(where, f"content is missing required {sorted(missing)}")
    if unknown:
        report.error(where, f"content has unknown languages {sorted(unknown)}")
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














def validate_corpus(
    data: dict, report: Report, required_langs: set[str], check_anchors: bool = True
) -> None:
    rules = data.get("grammar")
    if not isinstance(rules, list) or not rules:
        report.error("corpus", "grammar must be a non-empty array")
        return

    rule_ids: set[str] = set()
    for idx, rule in enumerate(rules):
        if not isinstance(rule, dict):
            report.error(f"rule[{idx}]", "not an object")
            continue
        validate_rule(rule, idx, rule_ids, report, required_langs)
        if check_anchors:
            _format_map_check.check_rule_format_map(rule, report)

    # Referential integrity for related_patterns (needs the full id set),
    # per-language title uniqueness and short_description distinctness.
    seen_titles: dict[str, dict[str, str]] = {lang: {} for lang in LANGS}
    seen_shorts: dict[tuple[str, str, str], list[str]] = {}
    for rule in rules:
        if not isinstance(rule, dict):
            continue
        rid = rule.get("rule_id", "?")
        for lang, c in (rule.get("content") or {}).items():
            if not isinstance(c, dict):
                continue
            for entry in c.get("related_patterns") or []:
                target = entry.get("rule_id") if isinstance(entry, dict) else None
                if isinstance(target, str) and target not in rule_ids:
                    report.error(
                        f"{rid}/{lang}",
                        f"related_patterns points to unknown rule_id {target}",
                    )
            if entry_self_reference(rid, c.get("related_patterns")):
                report.error(f"{rid}/{lang}", "related_patterns references itself")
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

    for (lang, pattern_key, _), rids in seen_shorts.items():
        unique_rids = sorted(set(rids))
        if len(unique_rids) > 1:
            for rid in unique_rids:
                report.error(
                    f"{rid}/{lang}",
                    f"short_description identical across rules sharing pattern "
                    f"{pattern_key!r}: {', '.join(r for r in unique_rids if r != rid)}",
                )




def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    as_json = "--json" in sys.argv
    default_path = _corpus_dir() / "grammar" / "grammar_v3.json"
    path = Path(args[0]) if args else default_path

    if not path.exists():
        print(f"file not found: {path}", file=sys.stderr)
        return 1

    raw = path.read_text(encoding="utf-8").lstrip("﻿")
    try:
        data = json.loads(raw)
    except json.JSONDecodeError as e:
        print(f"invalid JSON: {e}", file=sys.stderr)
        return 1

    report = Report()
    if data.get("schema") != 3:
        report.error("corpus", f"schema marker must be 3, got {data.get('schema')!r}")
    # Anchor guard: the legacy v2 corpus is retired; every shipped corpus
    # is v3 and carries surface kana patterns the heuristic can match.
    validate_corpus(data, report, REQUIRED_LANGS, check_anchors=True)

    rules = data.get("grammar") or []
    if as_json:
        print(
            json.dumps(
                {
                    "path": str(path),
                    "rules": len(rules),
                    "errors": report.errors,
                    "warnings": report.warnings,
                },
                ensure_ascii=False,
                indent=2,
            )
        )
    else:
        for line in report.errors:
            print(line)
        for line in report.warnings:
            print(line)
        print(
            f"\n{path}: {len(rules)} rules, {len(report.errors)} errors, {len(report.warnings)} warnings"
        )

    return 1 if report.errors else 0


if __name__ == "__main__":
    sys.exit(main())
