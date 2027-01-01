"""Part of train_d1.py: _main_part_9, extracted without behavior change (uwuwu#3493)."""

import json
import time
from pathlib import Path
import torch
from peft import LoraConfig, PeftModel, get_peft_model
from transformers import AutoModel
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

OUT = Path("/home/yurvon/xpu-model-bench/runs/lfm3-ab/d1_2b_judge_v62")


def _main_part_9(p, t0):
    base = AutoModel.from_pretrained(
        MODEL_ID,
        trust_remote_code=True,
        dtype=torch.bfloat16,
        attn_implementation="sdpa",
    ).to("xpu")
    print(f"loaded {time.perf_counter() - t0:.0f}s", flush=True)
    ckpts = sorted(OUT.glob("ckpt_*"), key=lambda p: int(p.name.split("_")[1]))
    start_step = 0
    if ckpts:
        ck = ckpts[-1]
        model = PeftModel.from_pretrained(base, ck / "adapter", is_trainable=True)
        meta = json.loads((ck / "meta.json").read_text())
        start_step = meta["step"]
        print(f"RESUME {ck.name}: step {start_step}", flush=True)
    else:
        targets = [
            n
            for n, m in base.named_modules()
            if n.split(".")[-1]
            in ("q_proj", "k_proj", "v_proj", "out_proj", "in_proj", "w1", "w2", "w3")
            and type(m).__name__ == "Linear"
            and getattr(m, "weight", None) is not None
            and "vision" not in n
        ]
        print(f"lora targets: {len(targets)}", flush=True)
        model = get_peft_model(
            base,
            LoraConfig(
                r=16,
                lora_alpha=32,
                lora_dropout=0.05,
                bias="none",
                task_type="CAUSAL_LM",
                target_modules=targets,
            ),
        )
    model.train()
    model.enable_input_require_grads()
    model.print_trainable_parameters()
    opt = torch.optim.AdamW(
        [p for p in model.parameters() if p.requires_grad], lr=LR, weight_decay=0.01
    )
    return (ck, ckpts, model, opt, p, start_step)
