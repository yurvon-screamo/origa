"""Training rows for the d1 judge fine-tune, with the golden leak guards.

judge_train_v62.jsonl holds faithful pair rows and tier item rows.
Golden-set rows must never train: faithful rows whose (state, lang)
was in a golden file are dropped, tier rows whose (state, positive)
is in the tier golden file are dropped, and a faithful row needs a
usable negative. The survivors are shuffled with a fixed seed and
split into a 600-row validation head and the training tail.
"""

from __future__ import annotations

import json
import random
from pathlib import Path

GOLDEN_DIR = Path("/home/yurvon/origa-translator/data/judge")
GOLDEN_FILES = ("golden_v4c", "golden_zh_v1", "golden_tier_v1")
TIER_OF = {"DEFECT": "0", "PARTIAL": "1", "OK": "2"}
VAL_ROWS = 600

# One training row: (kind, state, translation, lang, completion).
TrainRow = tuple[str, str, str, str, str]


def load_golden_states() -> set[tuple[str, str | None]]:
    """(state, lang) pairs of every golden file that exists."""
    golden_states: set[tuple[str, str | None]] = set()
    for name in GOLDEN_FILES:
        p = GOLDEN_DIR / f"{name}.jsonl"
        if not p.exists():
            continue
        for line in open(p, encoding="utf-8"):
            r = json.loads(line)
            golden_states.add((r["state"], r.get("lang")))
    return golden_states


def load_tier_holdout() -> set[tuple[str, str]]:
    """(state, translation) pairs of the tier golden file (exact guard)."""
    holdout: set[tuple[str, str]] = set()
    p = GOLDEN_DIR / "golden_tier_v1.jsonl"
    if p.exists():
        for line in open(p, encoding="utf-8"):
            r = json.loads(line)
            holdout.add((r["state"], r["translation"]))
    return holdout


def build_rows(
    data_path: Path, golden_states: set, tier_holdout: set
) -> list[TrainRow]:
    """Surviving rows of the training file, leak-guarded, in file order."""
    rows: list[TrainRow] = []
    for line in open(data_path, encoding="utf-8"):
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
    return rows


def split_train_val(rows: list[TrainRow]) -> tuple[list[TrainRow], list[TrainRow]]:
    """Fixed-seed shuffle, then the validation head and the training tail."""
    random.Random(7).shuffle(rows)
    return rows[VAL_ROWS:], rows[:VAL_ROWS]
