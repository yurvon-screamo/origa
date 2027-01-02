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
import sys
from pathlib import Path

from _cdn_corpus import corpus_dir as _corpus_dir
from grammar_corpus_validation import validate_corpus
from grammar_rule_validation import REQUIRED_LANGS
from grammar_validation_report import Report

__all__ = ["REQUIRED_LANGS", "Report", "validate_corpus"]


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
