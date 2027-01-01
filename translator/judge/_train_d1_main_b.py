"""Part of train_d1.py: _main_part_25, extracted without behavior change (uwuwu#3493)."""

import json
import math
import random
import time

import torch

EPOCHS, BS, ACCUM, LR, WARMUP, SEED, MAXLEN = 1, 4, 4, 1e-4, 0.03, 42, 448


def _main_part_25(batch_idx, ckpts, start_step, masked_ce, model, tok, val_encoded):
    random.Random(12345).shuffle(batch_idx)
    skip_batches = 0
    if ckpts:
        skip_batches = json.loads((ckpts[-1] / "meta.json").read_text())["batches"]
        print(f"RESUME skip {skip_batches} batches", flush=True)
    steps_total = math.ceil(len(batch_idx) / ACCUM) * EPOCHS
    warm = int(steps_total * WARMUP)

    def lr_at(s):
        if s < warm:
            return LR * s / max(1, warm)
        p = (s - warm) / max(1, steps_total - warm)
        return LR * 0.5 * (1 + math.cos(math.pi * min(p, 1.0)))

    def run_val():
        model.eval()
        tot, n = 0.0, 0
        with torch.no_grad():
            for s in range(0, len(val_encoded), BS):
                enc = val_encoded[s : s + BS]
                ml = max(len(ids) for ids, _ in enc)
                ii = [ids + [tok.pad_token_id] * (ml - len(ids)) for ids, _ in enc]
                ll = [lab + [-100] * (ml - len(lab)) for _, lab in enc]
                aa = [[1] * len(ids) + [0] * (ml - len(ids)) for ids, _ in enc]
                loss = masked_ce(
                    torch.tensor(ii).to("xpu"),
                    torch.tensor(ll).to("xpu"),
                    torch.tensor(aa).to("xpu"),
                )
                tot += loss.item() * len(ii)
                n += len(ii)
        model.train()
        torch.xpu.empty_cache()
        return tot / n

    step, t0 = start_step, time.perf_counter()
    return (lr_at, run_val, skip_batches, step, steps_total, t0)
