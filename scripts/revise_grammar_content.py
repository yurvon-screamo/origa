#!/usr/bin/env python3
"""Content revision worklist for the grammar corpus (#503 content pass).

The corpus content was LLM-generated without reference grounding, which
left hallucinations ("обман": examples that do not carry the taught form,
mistranslations) and level exhaustion (N1 explanation medians are half of
N2's). This tool drives a supervised revision against reference sources
(Hanabira CC-BY-SA datasets used for FACT-CHECKING ONLY — the license
strategy is "сверка, не копирование": no text is copied from them).

Modes:
    prepare  — match our N-level rules against reference points and emit a
               worklist JSON: per rule, our current RU/EN content plus the
               matched reference for side-by-side revision.
    apply    — validate and merge a revision batch (my hand-written
               content) back into the corpus.

Immutable per rule: rule_id, level, title, pattern, related_patterns,
keywords, format_map — the tokenizer/validators anchor on them. Only the
content fields (short_description, explanation, how_to_form, examples,
nuances, pro_tip) may change, in both locales or one.

Usage:
    python scripts/revise_grammar_content.py prepare --levels N1,N2 \
        --hanabira-dir /tmp/opencode/hanabira --out /tmp/opencode/worklist_n1n2.json
    python scripts/revise_grammar_content.py apply --batch /tmp/opencode/batch_001.json

Matching and the worklist live in grammar_reference_matching and
grammar_revision_worklist; this entry validates and applies revisions.
"""

import argparse
import json
import re
import sys
from pathlib import Path

from _cdn_corpus import corpus_dir as _corpus_dir
from grammar_revision_worklist import (
    CONTENT_FIELDS,
    LOCALES,
    MIN_EXAMPLES,
    build_worklist,
    count_by_level,
    load_references,
)

CORPUS = _corpus_dir() / "grammar" / "grammar_v3.json"
THIN_FIELDS = ("short_description", "explanation", "how_to_form", "examples")


def cmd_prepare(args: argparse.Namespace) -> int:
    data = json.loads(CORPUS.read_text(encoding="utf-8"))
    refs = load_references(Path(args.hanabira_dir) if args.hanabira_dir else None)
    levels = {x.strip() for x in args.levels.split(",")}
    worklist = build_worklist(data, refs, levels)

    out = Path(args.out)
    out.write_text(json.dumps(worklist, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"worklist: {len(worklist)} rules -> {out}")
    by_level = count_by_level(worklist)
    for key in sorted(by_level):
        print(f"  {key}: {by_level[key]}")
    return 0


def _validate_nuances(loc: str, value: object) -> list[str]:
    if not isinstance(value, dict):
        return [f"{loc}.nuances: must be an object"]
    errors = []
    for key in ("common_mistakes", "notes"):
        seq = value.get(key, [])
        if not isinstance(seq, list) or any(
            not isinstance(x, str) or not x.strip() for x in seq
        ):
            errors.append(f"{loc}.nuances.{key}: must be string list")
    return errors


def _validate_text_field(loc: str, field: str, value: object) -> list[str]:
    if not isinstance(value, str) or not value.strip():
        return [f"{loc}.{field}: empty"]
    if field in THIN_FIELDS and len(value.strip()) < 60:
        return [f"{loc}.{field}: too thin ({len(value.strip())} chars)"]
    return []


def _english_examples_errors(rev: dict) -> list[str]:
    if "English" not in rev or "examples" not in rev.get("English", {}):
        return []
    jp_lines = [
        line
        for line in rev["English"]["examples"].split("\n")
        if re.search(r"[ぁ-ヿ]", line)
    ]
    if len(jp_lines) < MIN_EXAMPLES:
        return [f"English.examples: {len(jp_lines)} JP lines, need >= {MIN_EXAMPLES}"]
    return []


def _validate_locale(loc: str, fields: dict, rev: dict) -> list[str]:
    errors = []
    for field, value in fields.items():
        if field not in CONTENT_FIELDS:
            errors.append(f"{loc}.{field}: immutable/unknown field")
            continue
        if field == "nuances":
            errors += _validate_nuances(loc, value)
            continue
        errors += _validate_text_field(loc, field, value)
    # Runs per locale iteration, as in the original single-loop form:
    # a two-locale revision reports the English examples error twice.
    errors += _english_examples_errors(rev)
    return errors


def validate_revision(rev: dict) -> list[str]:
    errors = []
    for loc in rev:
        if loc not in LOCALES:
            errors.append(f"unknown locale {loc!r}")
            continue
        errors += _validate_locale(loc, rev[loc], rev)
    return errors


def _batch_errors(batch: list[dict], by_id: dict[str, dict]) -> list[str]:
    errors = []
    for entry in batch:
        rid = entry.get("rule_id")
        rev = entry.get("revision")
        if rid not in by_id:
            errors.append(f"{rid}: unknown rule_id")
            continue
        if not isinstance(rev, dict) or not rev:
            errors.append(f"{rid}: empty revision")
            continue
        errors += [f"{rid}: {e}" for e in validate_revision(rev)]
    return errors


def cmd_apply(args: argparse.Namespace) -> int:
    batch = json.loads(Path(args.batch).read_text(encoding="utf-8"))
    data = json.loads(CORPUS.read_text(encoding="utf-8"))
    by_id = {r["rule_id"]: r for r in data["grammar"]}

    errors = _batch_errors(batch, by_id)
    if errors:
        for e in errors:
            print(f"ERROR {e}", file=sys.stderr)
        print(f"REFUSING: {len(errors)} errors, corpus untouched", file=sys.stderr)
        return 1

    applied = 0
    for entry in batch:
        rule = by_id[entry["rule_id"]]
        for loc, fields in entry["revision"].items():
            rule["content"][loc].update(fields)
        applied += 1

    CORPUS.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"applied {applied} rule revisions -> {CORPUS}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="mode", required=True)

    p_prepare = sub.add_parser("prepare", help="build a revision worklist")
    p_prepare.add_argument(
        "--levels", required=True, help="comma-separated, e.g. N1,N2"
    )
    p_prepare.add_argument(
        "--hanabira-dir", default=None, help="dir with grammar_N*.json refs"
    )
    p_prepare.add_argument("--out", required=True)

    p_apply = sub.add_parser("apply", help="merge a revision batch into the corpus")
    p_apply.add_argument("--batch", required=True)

    args = parser.parse_args()
    return cmd_prepare(args) if args.mode == "prepare" else cmd_apply(args)


if __name__ == "__main__":
    sys.exit(main())
