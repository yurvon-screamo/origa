#!/usr/bin/env python3
"""Quick encoder benchmark: train judge heads on a small set (default 3k),
evaluate on the golden pairs. One run per encoder.

Pooling / format handling:
  qwen3-embedding, jina-v5      -> last-token pooling, plain text
  e5-large-instruct             -> mean pooling, "Instruct+Query" state, plain candidate
  granite-embedding (BERT-arch) -> mean pooling, plain text
"""

import argparse
import json
import random
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from transformers import AutoModel, AutoTokenizer
import sys as _sys_3493
from pathlib import Path as _Path_3493
from _judge_quick_main_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_13,  # noqa: F401
    DATA,  # noqa: F401
)
from _judge_quick_main_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_3,  # noqa: F401
    ENCODERS,  # noqa: F401
    SEED,  # noqa: F401
)
from _judge_quick_main_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_21,  # noqa: F401
    EPOCHS,  # noqa: F401
    LR,  # noqa: F401
)
from _judge_quick_main_d import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_0,  # noqa: F401
)
from _judge_quick_main_e import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_12,  # noqa: F401
)

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_quick_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    Heads,  # noqa: F401
)


def main():
    (a, cand_texts, embed, golden, mode, model_id, r, states, t0, train) = (
        _main_part_0()
    )
    g_states = [r["state"] for r in golden]
    g_good = [r["good"] for r in golden]
    g_bad = [r["bad"] for r in golden]

    SV = {t: v for t, v in zip(states, embed(states, True))}
    CV = {t: v for t, v in zip(cand_texts, embed(cand_texts, False))}
    GS = {t: v for t, v in zip(g_states, embed(g_states, True))}
    GG = {t: v for t, v in zip(g_good, embed(g_good, False))}
    GB = {t: v for t, v in zip(g_bad, embed(g_bad, False))}
    (av, dim, hs, sc, sv) = _main_part_21(CV, t0, train, SV)
    ok_by_type = {}
    with torch.no_grad():
        for r in golden:
            sv = torch.from_numpy(GS[r["state"]]).unsqueeze(0)
            av = torch.stack(
                [torch.from_numpy(GG[r["good"]]), torch.from_numpy(GB[r["bad"]])]
            ).unsqueeze(0)
            sc = hs(sv, av)[0]
            good = sc[0].item() > sc[1].item()
            ok_by_type.setdefault(r["type"], []).append(good)
    _main_part_12(a, dim, hs, mode, model_id, ok_by_type)


if __name__ == "__main__":
    main()
