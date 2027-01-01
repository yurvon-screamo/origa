"""Part of train_d1.py: _main_part_6, extracted without behavior change (uwuwu#3493)."""

import torch
import torch.nn.functional as F
from _train_d1_main_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_25,  # noqa: F401
    EPOCHS,  # noqa: F401
    BS,  # noqa: F401
    ACCUM,  # noqa: F401
    LR,  # noqa: F401
    WARMUP,  # noqa: F401
    SEED,  # noqa: F401
    MAXLEN,  # noqa: F401
)


def _main_part_6(ckpts, encode_row, opt, r, train_rows, val_rows, model):
    if ckpts:
        opt.load_state_dict(
            torch.load(ckpts[-1] / "opt.pt", map_location="xpu", weights_only=True)
        )
        torch.xpu.empty_cache()

    def masked_ce(ids, labels, attn):
        out = model(input_ids=ids, attention_mask=attn, use_cache=False)
        logits = out.logits if hasattr(out, "logits") else out[0]
        sl = labels[:, 1:]
        m = sl != -100
        return F.cross_entropy(logits[:, :-1, :][m].float(), sl[m])

    encoded = [encode_row(*r) for r in train_rows]
    print(f"pretokenize done: {len(encoded)}", flush=True)
    val_encoded = [encode_row(*r) for r in val_rows]
    order = sorted(range(len(encoded)), key=lambda i: len(encoded[i][0]))
    batch_idx = [order[s : s + BS] for s in range(0, len(order), BS)]
    return (batch_idx, encoded, masked_ce, r, val_encoded)
