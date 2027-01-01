"""Part of revise_grammar_content.py, extracted without behavior change (uwuwu#3493)."""
import argparse
import json
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _revise_grammar_content_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    CONTENT_FIELDS,
    LOCALES,
    MIN_EXAMPLES,
    validate_revision,
)
from _revise_grammar_content_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    CORPUS,
    _bigrams,
    load_references,
    _example_jp_count,
    cmd_apply,
)
from _revise_grammar_content_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    _ROMAJI_PAREN,
    _ANY_PAREN,
    _NON_JP,
    _jp_core,
    match_score,
    _quality_flag,
)
from revise_grammar_content_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    best_reference,
)

def cmd_prepare(args: argparse.Namespace) -> int:
    data = json.loads(CORPUS.read_text(encoding="utf-8"))
    refs = load_references(Path(args.hanabira_dir) if args.hanabira_dir else None)
    levels = {x.strip() for x in args.levels.split(",")}

    worklist, matched = [], 0
    for rule in data["grammar"]:
        if rule["level"] not in levels:
            continue
        pattern = (
            rule["content"]["English"].get("pattern")
            or rule["content"]["English"]["title"]
        )
        ref, score = (None, 0.0)
        if refs:
            ref, score = best_reference(pattern, refs)
            if score < 0.5:
                ref = None
        if ref:
            matched += 1
        worklist.append(
            {
                "rule_id": rule["rule_id"],
                "level": rule["level"],
                "title": rule["content"]["English"]["title"],
                "pattern": pattern,
                "done": False,
                "priority_flags": _quality_flag(rule["content"]),
                "our": {
                    loc: {f: rule["content"][loc][f] for f in CONTENT_FIELDS}
                    for loc in LOCALES
                },
                "reference": {
                    "title": ref["title"] if ref else None,
                    "level": ref["level"] if ref else None,
                    "match_score": round(score, 2),
                    "short_explanation": ref["short_explanation"] if ref else None,
                    "long_explanation": ref["long_explanation"] if ref else None,
                    "formation": ref["formation"] if ref else None,
                    "examples": ref["examples"] if ref else None,
                },
                "revision": None,
            }
        )

    out = Path(args.out)
    out.write_text(json.dumps(worklist, ensure_ascii=False, indent=1), encoding="utf-8")
    by_level = {}
    for w in worklist:
        key = w["level"] + ("/ref" if w["reference"]["title"] else "/no-ref")
        by_level[key] = by_level.get(key, 0) + 1
    print(f"worklist: {len(worklist)} rules -> {out}")
    for key in sorted(by_level):
        print(f"  {key}: {by_level[key]}")
    return 0
