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
from _validate_grammar_v3_rule_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_3,  # noqa: F401
    LEVELS,  # noqa: F401
)
from _validate_grammar_v3_rule_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_0,  # noqa: F401
)
from _validate_grammar_v3_rule_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_rule_part_2,  # noqa: F401
    LANGS,  # noqa: F401
)
from _validate_grammar_v3_corpus_b import _check_rule_titles  # noqa: E402 — extracted helper (uwuwu#3493)
from _validate_grammar_v3_corpus_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _validate_corpus_part_2,  # noqa: F401
)
from _validate_grammar_v3_rule_main import validate_rule  # noqa: E402, F401 — extracted (uwuwu#3493)

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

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


# v3 mandates all four locales: the client's locale fallback was removed
# (#503 content pass), so a missing Korean/Vietnamese section would ship
# an empty terminal to those users instead of the old English projection.
REQUIRED_LANGS = {"English", "Russian", "Korean", "Vietnamese"}

# Emoji / slop markers: pictographs, symbols, variation selectors, ZWJ.
# Deliberately broad; arrows (U+2192 →) and CJK punctuation stay allowed.

# Bold lead at the start of a line (leading indent allowed) glued to the
# following text by a single newline instead of a blank-line separator —
# regression guard for the #2585 content pass (its NFT-1). Run-in leads
# ("**Lead**: text", "**Lead:** text") sit on the same line and stay clean,
# as do a blank/whitespace-only separator line and an empty tail.

# Characters outside JIS X 0213 that legitimately appear in grammar content.


def validate_corpus(
    data: dict, report: Report, required_langs: set[str], check_anchors: bool = True
) -> None:
    rules = data.get("grammar")
    if not isinstance(rules, list) or not rules:
        report.error("corpus", "grammar must be a non-empty array")
        return

    (rule_ids, seen_shorts, seen_titles) = _validate_corpus_part_2(
        check_anchors, report, required_langs, rules
    )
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
            _check_rule_titles(rid, lang, c, seen_titles, seen_shorts, report)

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
