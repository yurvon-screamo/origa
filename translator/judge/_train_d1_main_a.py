"""Part of train_d1.py: _main_part_8, extracted without behavior change (uwuwu#3493)."""

from _train_d1_a import state_of
from _train_d1_main_b import MAXLEN
import json
import random
import time
from pathlib import Path
from transformers import AutoModel, AutoTokenizer
from d1pkg.prompt import as_question, render  # noqa: E402

TIER_Q = json.loads(
    Path("/home/yurvon/origa-translator/data/judge/tier_question_v6.json").read_text()
)

MODEL_ID = "LiquidAI/d1-2B"

FAITHFUL_Q = {
    "type": "noul",
    "instructions": (
        "Is the translation a faithful rendering of the Japanese text into "
        "the target locale (correct meaning, no hallucination, no omission, "
        "no wrong language)?"
    ),
    "criteria": {
        "false": "The translation is NOT faithful: wrong meaning, hallucinated or "
        "dropped details, meaning inversion, wrong names, or wrong language",
        "true": "The translation IS faithful: exact meaning preserved, nothing "
        "invented or dropped, correct names, fully in the target language",
    },
}

def _main_part_8(r, rows):
    random.Random(7).shuffle(rows)
    val_rows = rows[:600]
    train_rows = rows[600:]
    print(
        f"rows: train {len(train_rows)} val {len(val_rows)} "
        f"(tier rows: {sum(1 for r in rows if r[0] == 'tier')})",
        flush=True,
    )
    tok = AutoTokenizer.from_pretrained(MODEL_ID, trust_remote_code=True)
    tok.truncation_side = "left"
    q_faithful = as_question(FAITHFUL_Q)
    q_tier = as_question(TIER_Q)
    assert len(tok("Yes", add_special_tokens=False)["input_ids"]) == 1
    for d in "012":
        assert len(tok(d, add_special_tokens=False)["input_ids"]) == 1
    def encode_row(kind, state, translation, lang, completion):
        if kind == "tier":
            q = q_tier
        else:
            q = q_faithful
        prompt = render(
            tokenizer=tok,
            state=state_of(state, translation, lang),
            q=q,
            bos=tok.bos_token,
        )
        ids = tok(prompt, truncation=True, max_length=MAXLEN, add_special_tokens=False)[
            "input_ids"
        ]
        comp = tok(completion, add_special_tokens=False)["input_ids"]
        return ids + comp, [-100] * len(ids) + comp
    t0 = time.perf_counter()
    return (encode_row, r, t0, tok, train_rows, val_rows)
