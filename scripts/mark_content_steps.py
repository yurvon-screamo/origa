"""Write the ``step`` field into ``kanji.json`` and ``grammar_v3.json``.

The rule and the band map live in ``_step_marking.py``. This script reads
the two corpus files, marks every entry, prints the tier boundaries and
rewrites the files with the same JSON layout (indent 2, no ASCII escapes).
The old ``jlpt``/``level`` fields stay: onboarding, the backend and the
reference mapping read them.

Usage::

    uv run --project scripts python scripts/mark_content_steps.py --dry-run
    uv run --project scripts python scripts/mark_content_steps.py --only kanji
    uv run --project scripts python scripts/mark_content_steps.py

Grammar is marked only with the owner's explicit sanction: the owner's word
of 02.01.2027 was «порежем тоже по частоте», and rules have no frequency
field, so they are cut by file order. ``--only grammar`` refuses without
``--grammar-by-file-order-approved``; the flag is the operator's statement
that the sanction was given.

After a write run rebuild the blobs and bump the corpus pins:
``cargo run -p utils -- build-cdn-rkyv``,
``cargo run -p utils -- build-grammar-precompute``.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import _cdn_corpus
from _step_marking import (
    GRAMMAR_FILE,
    KANJI_FILE,
    OVERRIDES_FILE,
    boundary_report,
    mark_grammar,
    mark_kanji,
)


def load_overrides(repo_root: Path) -> tuple[dict[str, str], dict[str, str]]:
    path = repo_root / OVERRIDES_FILE
    if not path.exists():
        return {}, {}
    data = json.loads(path.read_text(encoding="utf-8"))
    return dict(data.get("kanji", {})), dict(data.get("grammar", {}))


def dump(data: object, trailing_newline: bool) -> str:
    text = json.dumps(data, ensure_ascii=False, indent=2)
    return text + "\n" if trailing_newline else text


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument(
        "--cdn-dir",
        type=Path,
        default=None,
        help="corpus root (default: $ORIGA_CDN_DIR or ~/origa-cdn)",
    )
    parser.add_argument("--only", choices=("kanji", "grammar", "all"), default="all")
    parser.add_argument(
        "--dry-run", action="store_true", help="print the boundaries, write nothing"
    )
    parser.add_argument(
        "--grammar-by-file-order-approved",
        action="store_true",
        help="the owner sanctioned cutting grammar by file order instead of frequency",
    )
    args = parser.parse_args(argv)

    repo_root = Path(__file__).resolve().parent.parent
    cdn_dir = args.cdn_dir or _cdn_corpus.corpus_dir()
    kanji_path = cdn_dir / KANJI_FILE
    grammar_path = cdn_dir / GRAMMAR_FILE
    kanji_raw = kanji_path.read_text(encoding="utf-8")
    grammar_raw = grammar_path.read_text(encoding="utf-8")
    kanji_doc = json.loads(kanji_raw)
    grammar_doc = json.loads(grammar_raw)
    kanji_overrides, grammar_overrides = load_overrides(repo_root)

    marked_kanji = mark_kanji(kanji_doc["kanji"], kanji_overrides)
    marked_rules = mark_grammar(grammar_doc["grammar"], grammar_overrides)
    for line in boundary_report(
        kanji_doc["kanji"], grammar_doc["grammar"], marked_kanji, marked_rules
    ):
        print(line)

    wants_grammar = args.only in ("grammar", "all")
    if wants_grammar and not args.dry_run and not args.grammar_by_file_order_approved:
        print(
            "refused: grammar is cut by file order, not by frequency; the owner's sanction "
            "is required (pass --grammar-by-file-order-approved)",
            file=sys.stderr,
        )
        return 2
    if args.dry_run:
        print("dry run: nothing written")
        return 0

    if args.only in ("kanji", "all"):
        for entry in kanji_doc["kanji"]:
            entry["step"] = marked_kanji[entry["kanji"]]
        kanji_path.write_text(
            dump(kanji_doc, kanji_raw.endswith("\n")), encoding="utf-8"
        )
        print(f"written {kanji_path}")
    if wants_grammar:
        for rule in grammar_doc["grammar"]:
            rule["step"] = marked_rules[rule["rule_id"]]
        grammar_path.write_text(
            dump(grammar_doc, grammar_raw.endswith("\n")), encoding="utf-8"
        )
        print(f"written {grammar_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
