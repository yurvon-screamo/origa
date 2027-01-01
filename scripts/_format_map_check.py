"""format_map ↔ pattern consistency check (schema v3 only).

Guards the quiz/tokenizer anchor against content drift: the kana a rule's
``format_map`` chain produces must be visible inside the rule's own
``pattern``. This is the tripwire for the v2→v3 migration bug class where
a rule's content was rewritten but the v2-era anchor survived — the
～ます／～です rule shipped with the honorific お～ください anchor
(VerbToOKudasai), so its quiz presented お開きください as the correct
"polite ます/です" form.

The check is heuristic (substring overlap, not conjugation-aware): it is
a deploy gate against wrong-action-family anchors, not a semantics
verifier. Known-good chains the heuristic cannot prove live in
``KNOWN_GOOD`` with one-line justifications.
"""

from __future__ import annotations

import re
from typing import TYPE_CHECKING, Final
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _format_map_check_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FORMAT_ACTION_SIGNATURES,  # noqa: F401
    _signature,  # noqa: F401
    _chain_signatures,  # noqa: F401
)
from _format_map_check_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _RUN_RE,  # noqa: F401
    _OPTIONALITY_RE,  # noqa: F401
    pattern_substrings,  # noqa: F401
)


if TYPE_CHECKING:
    # Runtime import would be circular (validate_grammar_v3 imports this
    # module); the Report type is annotation-only.
    from validate_grammar_v3 import Report

# Kana a FormatAction contributes to the produced form. Mirrors the Rust
# enum ``FormatAction`` (origa/src/dictionary/grammar.rs) — keep in sync:
# a variant added in Rust without an entry here emits a WARN on the first
# corpus rule that uses it. Stem operations (no fixed tail) and removals
# map to "" — a legal empty contribution, never a WARN.

# Chains the substring heuristic cannot prove but that are verified
# correct. Keyed (rule_id, action_name, signature); drop an entry when the
# corpus stops using it. Extra entries are harmless (they simply never fire).
KNOWN_GOOD: Final[frozenset[tuple[str, str, str]]] = frozenset(
    {
        # ～ておく → とく is the contracted おく; shares single kana only.
        ("01G000000000000000KR000000", "VerbToToku", "とく"),
        # ～てみる → てみ + みます (polite ます of みる); shared み is 1 kana.
        ("01G000000000000000TM000000", "AddPostfix", "みます"),
        # ～て来る → 来ます (polite ます of 来る); shared 来 is 1 kanji.
        ("01G000000000000000WC000000", "AddPostfix", "来ます"),
        # お～する → します (polite ます of する); shared す is 1 kana.
        ("01G000000000000000ZR000000", "VerbToOShimasu", "します"),
        # Causative せる attaches as （さ）せて…; patterns show せて, not せる.
        ("01G000000000000000YW000000", "VerbToCausative", "せる"),
        ("01KV2BRAW30ESEMGXK3N2PTAEN", "VerbToCausative", "せる"),
        ("01KV2BRAW30ESEMGXK3N2PTAEK", "VerbToCausative", "せる"),
        ("01KV2BRAW30ESEMGXK3N2PTAEM", "VerbToCausative", "せる"),
        ("01KV2BRAW30ESEMGXK3N2PTAEJ", "VerbToCausative", "せる"),
    }
)

# Hiragana + katakana (incl. ー) + CJK ideographs: the runs that carry the
# pattern's visible kana. Katakana is future-proofing (0 occurrences in the
# current corpus; dropping it would only ever skip, never false-ERROR).


def check_rule_format_map(rule: dict, report: Report) -> None:
    """ERROR when a POS chain's signatures share no ≥2-char kana run with
    the rule's pattern (union across locales). One failing chain fails the
    rule; chains whose effective signature is <2 kana, and patterns that
    yield no ≥2-char kana at all, are skipped."""
    format_map = rule.get("format_map")
    if not isinstance(format_map, dict) or not format_map:
        return
    rule_id = rule.get("rule_id", "?")

    patterns = [
        content["pattern"]
        for content in (rule.get("content") or {}).values()
        if isinstance(content, dict) and isinstance(content.get("pattern"), str)
    ]
    substrings: set[str] = set()
    for pattern in patterns:
        substrings |= pattern_substrings(pattern)

    for pos, actions in format_map.items():
        loc = f"{rule_id}/format_map/{pos}"
        if not isinstance(actions, list):
            report.error(loc, f"format_map.{pos} must be a list of actions")
            continue
        signatures = _chain_signatures(actions, loc, report)
        if not any(len(sig) >= 2 for _, sig in signatures):
            continue  # effective signature <2 kana — nothing to match
        if not substrings:
            continue  # pattern yields no ≥2-char kana — nothing to match
        ok = any(
            (rule_id, name, sig) in KNOWN_GOOD  # verified-correct chain
            or any(sub in sig for sub in substrings)
            or len(sig) < 2  # single-kana tail: too weak to judge
            for name, sig in signatures
        )
        if not ok:
            tails = [sig for _, sig in signatures]
            report.error(
                loc,
                f"format_map signatures {tails!r} share no kana run with "
                f"pattern(s) {patterns!r} — anchor/content mismatch?",
            )
