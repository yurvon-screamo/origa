#!/usr/bin/env python3
"""d1-2B judge v6 fine-tune: v5 pairs (noul-faithful) + tier block (score 0-2).

Two row kinds in judge_train_v6.jsonl:
  question="faithful": pair rows -> positive=>Yes, negative=>No (noul w/ criteria)
  question="tier":     item rows  => digit completion ("0" defective / "1" valid / "2" exact)

Same recipe as the v5/60k runs: LoRA r16 a32, bs4 x accum4, LR 1e-4 cosine,
length-bucketing, empty_cache/20 steps, ckpt+auto-resume/1000 steps, XPU.
"""

import json
import math
import random
import shutil
import sys
import time
from pathlib import Path

import torch
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from peft import LoraConfig, PeftModel, get_peft_model
from transformers import AutoModel, AutoTokenizer
import sys as _sys_3493
from pathlib import Path as _Path_3493
from _train_d1_main_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_8,  # noqa: F401
    TIER_Q,  # noqa: F401
    MODEL_ID,  # noqa: F401
    FAITHFUL_Q,  # noqa: F401
)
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
from _train_d1_main_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_9,  # noqa: F401
    OUT,  # noqa: F401
)
from _train_d1_main_d import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_3,  # noqa: F401
    DATA,  # noqa: F401
    TIER_OF,  # noqa: F401
)
from _train_d1_main_e import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_6,  # noqa: F401
)

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _train_d1_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LANG_NAME,  # noqa: F401
    state_of,  # noqa: F401
)


SNAP = Path(snapshot_download("LiquidAI/d1-2B"))
PKG = Path("/tmp/opencode/lfm-spike/ab/d1pkg")
PKG.mkdir(parents=True, exist_ok=True)
for f in SNAP.glob("*.py"):
    shutil.copy(f, PKG / f.name)
sys.path.insert(0, str(PKG.parent))
from d1pkg.prompt import as_question, render  # noqa: E402


CKPT_EVERY = 1000

random.seed(SEED)
torch.manual_seed(SEED)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    golden_states = set()
    for g in ("golden_v4c", "golden_zh_v1", "golden_tier_v1"):
        p = Path("/home/yurvon/origa-translator/data/judge") / f"{g}.jsonl"
        if not p.exists():
            continue
        for line in open(p, encoding="utf-8"):
            r = json.loads(line)
            golden_states.add((r["state"], r.get("lang")))
    # golden_tier rows leak-guard by exact (state, translation)
    (line, n, p, r, rows) = _main_part_3(golden_states, line, p, r)
    (encode_row, r, t0, tok, train_rows, val_rows) = _main_part_8(r, rows)
    (ck, ckpts, model, n, opt, p, start_step) = _main_part_9(n, p, t0)
    (batch_idx, encoded, masked_ce, r, val_encoded) = _main_part_6(
        ckpts, encode_row, opt, r, train_rows, val_rows, model
    )
    (lr_at, run_val, skip_batches, step, steps_total, t0) = _main_part_25(
        batch_idx, ckpts, start_step, masked_ce, model, tok, val_encoded
    )
    opt.zero_grad(set_to_none=True)
    micro = 0
    for bi, idxs in enumerate(batch_idx[skip_batches:], start=skip_batches):
        enc = [encoded[i] for i in idxs]
        ml = max(len(ids) for ids, _ in enc)
        ii = [ids + [tok.pad_token_id] * (ml - len(ids)) for ids, _ in enc]
        ll = [lab + [-100] * (ml - len(lab)) for _, lab in enc]
        aa = [[1] * len(ids) + [0] * (ml - len(ids)) for ids, _ in enc]
        loss = masked_ce(
            torch.tensor(ii).to("xpu"),
            torch.tensor(ll).to("xpu"),
            torch.tensor(aa).to("xpu"),
        )
        (loss / ACCUM).backward()
        micro += 1
        batches_done = bi + 1
        if micro == ACCUM or bi + 1 >= len(batch_idx):
            for g in opt.param_groups:
                g["lr"] = lr_at(step)
            opt.step()
            opt.zero_grad(set_to_none=True)
            micro = 0
            step += 1
            if step % 20 == 0:
                torch.xpu.empty_cache()
            if step % 100 == 0:
                done = batches_done / len(batch_idx)
                eta = (
                    (time.perf_counter() - t0)
                    / max(1, step - start_step)
                    * (steps_total - step)
                )
                print(
                    f"step {step}/{steps_total} ({done:.0%}) loss {loss.item():.4f} "
                    f"eta {eta / 60:.0f}m",
                    flush=True,
                )
            if step % CKPT_EVERY == 0 or step >= steps_total:
                ck = OUT / f"ckpt_{step:05d}"
                (ck / "adapter").mkdir(parents=True, exist_ok=True)
                model.save_pretrained(ck / "adapter")
                torch.save(opt.state_dict(), ck / "opt.pt")
                (ck / "meta.json").write_text(
                    json.dumps({"step": step, "batches": batches_done})
                )
                torch.xpu.empty_cache()
                print(f"checkpoint {ck.name} (val_loss {run_val():.4f})", flush=True)

    print(f"FINAL val_loss {run_val():.4f}", flush=True)
    (OUT / "adapter").mkdir(parents=True, exist_ok=True)
    model.save_pretrained(OUT / "adapter")
    print("saved final adapter", flush=True)


if __name__ == "__main__":
    main()
