"""Building the revision worklist: our content beside its reference.

Per rule at the requested levels: the current EN/RU content fields, a
cheap quality flag saying what needs attention first, and the best
matching Hanabira reference (score >= 0.5) for side-by-side revision.
Only content fields travel into the worklist; identity fields never
leave the corpus rule.
"""

from __future__ import annotations

import json
import re
from pathlib import Path

from grammar_reference_matching import best_reference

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


def load_references(hanabira_dir: Path | None) -> list[dict]:
    refs: list[dict] = []
    if not hanabira_dir:
        return refs
    for path in sorted(hanabira_dir.glob("grammar_N*.json")):
        level = re.search(r"(N[1-5])", path.stem).group(1)
        for item in json.loads(path.read_text(encoding="utf-8")):
            refs.append(
                {
                    "title": item.get("title", ""),
                    "level": level,
                    "short_explanation": item.get("short_explanation", ""),
                    "long_explanation": item.get("long_explanation", ""),
                    "formation": item.get("formation", ""),
                    "examples": item.get("examples", []),
                }
            )
    return refs


def _example_jp_count(examples: str) -> int:
    return len([line for line in examples.split("\n") if re.search(r"[ぁ-ヿ]", line)])


def _quality_flag(our: dict) -> str:
    """Cheap priority heuristics: which rules need attention first."""
    flags = []
    for loc in LOCALES:
        c = our[loc]
        if len(c["explanation"].strip()) < 150:
            flags.append(f"thin-explanation/{loc[:2].lower()}")
        if _example_jp_count(c["examples"]) < MIN_EXAMPLES:
            flags.append(f"few-examples/{loc[:2].lower()}")
        jp = [line for line in c["examples"].split("\n") if re.search(r"[ぁ-ヿ]", line)]
        tr = [
            line
            for line in c["examples"].split("\n")
            if re.search(r"[а-яА-Яa-z]", line)
        ]
        if jp and len(jp) > len(tr):
            flags.append(f"untranslated-examples/{loc[:2].lower()}")
    return ",".join(sorted(set(flags)))


def _reference_block(ref: dict | None, score: float) -> dict:
    return {
        "title": ref["title"] if ref else None,
        "level": ref["level"] if ref else None,
        "match_score": round(score, 2),
        "short_explanation": ref["short_explanation"] if ref else None,
        "long_explanation": ref["long_explanation"] if ref else None,
        "formation": ref["formation"] if ref else None,
        "examples": ref["examples"] if ref else None,
    }


def worklist_entry(rule: dict, refs: list[dict]) -> dict:
    """One worklist row: our content, quality flag, matched reference."""
    content = rule["content"]
    pattern = content["English"].get("pattern") or content["English"]["title"]
    ref, score = (None, 0.0)
    if refs:
        ref, score = best_reference(pattern, refs)
        if score < 0.5:
            ref = None
    return {
        "rule_id": rule["rule_id"],
        "level": rule["level"],
        "title": content["English"]["title"],
        "pattern": pattern,
        "done": False,
        "priority_flags": _quality_flag(content),
        "our": {loc: {f: content[loc][f] for f in CONTENT_FIELDS} for loc in LOCALES},
        "reference": _reference_block(ref, score),
        "revision": None,
    }


def build_worklist(data: dict, refs: list[dict], levels: set[str]) -> list[dict]:
    """Worklist rows for the rules at the requested levels, corpus order."""
    return [
        worklist_entry(rule, refs)
        for rule in data["grammar"]
        if rule["level"] in levels
    ]


def count_by_level(worklist: list[dict]) -> dict[str, int]:
    by_level: dict[str, int] = {}
    for w in worklist:
        key = w["level"] + ("/ref" if w["reference"]["title"] else "/no-ref")
        by_level[key] = by_level.get(key, 0) + 1
    return by_level
