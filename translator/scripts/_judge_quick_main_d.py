"""Part of judge_quick.py: _main_part_0, extracted without behavior change (uwuwu#3493)."""

import argparse
import json
import time
from _judge_quick_main_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_13,  # noqa: F401
    DATA,  # noqa: F401
)
from _judge_quick_main_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_3,  # noqa: F401
    ENCODERS,  # noqa: F401
    SEED,  # noqa: F401
)


def _main_part_0():
    ap = argparse.ArgumentParser()
    ap.add_argument("--encoder", required=True, choices=ENCODERS)
    ap.add_argument("--train-n", type=int, default=3000)
    (a, mode, model_id, rng, tok, model) = _main_part_3(ap)
    E5Q = (
        "Instruct: Given a Japanese sentence, select its correct translation "
        "among candidates\nQuery: {t}"
    )
    (embed, train) = _main_part_13(a, tok, model, mode, E5Q)
    rng.shuffle(train)
    train = train[: a.train_n]
    golden = [json.loads(line) for line in open(DATA / a.golden_file, encoding="utf-8")]
    print(f"[{a.encoder}] train {len(train)} | golden {len(golden)}", flush=True)
    t0 = time.perf_counter()
    states, cand_texts, cand_of = [], [], []
    for r in train:
        cand_of.append(len(cand_texts))
        states.append(r["state"])
        cand_texts += [r["positive"], *r["negatives"]]
    return (a, cand_texts, embed, golden, mode, model_id, r, states, t0, train)
