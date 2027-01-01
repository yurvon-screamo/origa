"""Part of train_d1.py: _main_part_3, extracted without behavior change (uwuwu#3493)."""
import json
from pathlib import Path

DATA = Path("/home/yurvon/origa-translator/data/judge/judge_train_v62.jsonl")

TIER_OF = {"DEFECT": "0", "PARTIAL": "1", "OK": "2"}

def _load_tier_holdout():
    holdout = set()
    path = Path("/home/yurvon/origa-translator/data/judge/golden_tier_v1.jsonl")
    if path.exists():
        for line in open(path, encoding="utf-8"):
            row = json.loads(line)
            holdout.add((row["state"], row["translation"]))
    return holdout


def _main_part_3(golden_states, line, p, r):
    tier_holdout = _load_tier_holdout()
    p = Path("/home/yurvon/origa-translator/data/judge/golden_tier_v1.jsonl")
    rows = []
    for line in open(DATA, encoding="utf-8"):
        r = json.loads(line)
        if r.get("question") == "tier":
            if (r["state"], r["positive"]) in tier_holdout:
                continue
            rows.append(
                ("tier", r["state"], r["positive"], r["lang"], TIER_OF[r["tier"]])
            )
        else:
            if (r["state"], r["lang"]) in golden_states:
                continue
            neg = next((n for n in r["negatives"] if n and n != r["positive"]), None)
            if neg is None:
                continue
            rows.append(("faithful", r["state"], r["positive"], r["lang"], "Yes"))
            rows.append(("faithful", r["state"], neg, r["lang"], "No"))
    return (line, n, p, r, rows)
