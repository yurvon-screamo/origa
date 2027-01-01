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
"""

import argparse
import json
import re
import sys
from pathlib import Path
from _cdn_corpus import corpus_dir as _corpus_dir
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _revise_grammar_content_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CONTENT_FIELDS,  # noqa: F401
    LOCALES,  # noqa: F401
    MIN_EXAMPLES,  # noqa: F401
    validate_revision,  # noqa: F401
)
from _revise_grammar_content_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CORPUS,  # noqa: F401
    _bigrams,  # noqa: F401
    load_references,  # noqa: F401
    _example_jp_count,  # noqa: F401
    cmd_apply,  # noqa: F401
)
from _revise_grammar_content_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _ROMAJI_PAREN,  # noqa: F401
    _ANY_PAREN,  # noqa: F401
    _NON_JP,  # noqa: F401
    _jp_core,  # noqa: F401
    match_score,  # noqa: F401
    _quality_flag,  # noqa: F401
)
from revise_grammar_content_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    best_reference,  # noqa: F401
)
from revise_grammar_content_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    cmd_prepare,  # noqa: F401
)


TEXT_FIELDS = tuple(f for f in CONTENT_FIELDS if f != "nuances")


# ───────────────────────── matching ─────────────────────────


# ───────────────────────── prepare ─────────────────────────


# ───────────────────────── apply ─────────────────────────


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
