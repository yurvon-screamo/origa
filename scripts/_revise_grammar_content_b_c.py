"""Part of _revise_grammar_content_b.py, extracted without behavior change (uwuwu#3493)."""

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

CORPUS = _corpus_dir() / "grammar" / "grammar_v3.json"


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


def cmd_apply(args: argparse.Namespace) -> int:
    batch = json.loads(Path(args.batch).read_text(encoding="utf-8"))
    data = json.loads(CORPUS.read_text(encoding="utf-8"))
    by_id = {r["rule_id"]: r for r in data["grammar"]}

    errors = []
    applied = 0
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

    if errors:
        for e in errors:
            print(f"ERROR {e}", file=sys.stderr)
        print(f"REFUSING: {len(errors)} errors, corpus untouched", file=sys.stderr)
        return 1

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
