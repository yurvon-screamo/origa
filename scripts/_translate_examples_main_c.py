"""Part of translate_examples.py: _main_part_1, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import time
from pathlib import Path
import torch
from _translate_examples_main_b import (  # noqa: E402 — extracted helper (uwuwu#3493)
    _main_part_10,

    LOCALES,
)
from _translate_examples_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    RE_HANGUL,
    RE_CYR,
    RE_KANA,
    RE_CJK,
    RE_LATIN,
    RE_VI_MARK,
    detect_language,
    Heads,
)

HEADS = Path("/home/yurvon/origa-translator/model/judge_heads_v3.pt")

def _main_part_1(done, rows):
    JUDGE_RETRY_BLOCKS = 20  # probe the embeddings server every N blocks
    heads = None
    try:
        ck = torch.load(HEADS, map_location="cpu")
        heads = Heads(ck["dim"])
        heads.load_state_dict(ck["heads"])
        heads.eval()
        judge_ok = True
        print("judge v3 heads loaded", flush=True)
    except Exception as e:  # judge is optional: embeddings server may be down
        print(f"judge unavailable ({e}); running generation-only", flush=True)
    pending = [(r, L) for r in rows for L in LOCALES if (r["i"], L) not in done]
    print(f"to translate: {len(pending)}", flush=True)
    t0 = time.perf_counter()
    return (JUDGE_RETRY_BLOCKS, L, ck, heads, judge_ok, pending, r, t0)
