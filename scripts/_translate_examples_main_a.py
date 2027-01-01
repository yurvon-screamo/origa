"""Part of translate_examples.py: _main_part_0, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path
from _cdn_corpus import corpus_dir

WORK = Path("/tmp/opencode/examples_tr")

DATA = corpus_dir() / "examples" / "data"


def _main_part_0():
    WORK.mkdir(parents=True, exist_ok=True)
    files = sorted(DATA.glob("s*.json"))
    rows: list[dict] = []
    for f in files:
        rows += json.loads(f.read_text(encoding="utf-8"))
    print(f"sentences: {len(rows)}", flush=True)
    done_f = WORK / "translations.jsonl"
    done: dict[tuple[int, str], dict] = {}
    if done_f.exists():
        for line in done_f.read_text(encoding="utf-8").splitlines():
            if line.strip():
                d = json.loads(line)
                done[(d["i"], d["lang"])] = d
    print(f"resume: {len(done)} translations already present", flush=True)
    judge_ok = False
    judge_retry_at = 0
    return (done, done_f, f, files, judge_ok, judge_retry_at, rows)
