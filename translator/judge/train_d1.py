#!/usr/bin/env python3
"""d1-2B judge v6 fine-tune: v5 pairs (noul-faithful) + tier block (score 0-2).

Two row kinds in judge_train_v6.jsonl:
  question="faithful": pair rows -> positive=>Yes, negative=>No (noul w/ criteria)
  question="tier":     item rows  => digit completion ("0" defective / "1" valid / "2" exact)

Same recipe as the v5/60k runs: LoRA r16 a32, bs4 x accum4, LR 1e-4 cosine,
length-bucketing, empty_cache/20 steps, ckpt+auto-resume/1000 steps, XPU.

Rows (with the golden leak guards) live in judge_train_rows; this file
owns the tokenizer/model setup, encoding, batches and the training loop.
"""

import json
import math
import random
import shutil
import sys
import time
from collections.abc import Callable
from pathlib import Path

import torch
import torch.nn.functional as F
from huggingface_hub import snapshot_download
from peft import LoraConfig, PeftModel, get_peft_model
from transformers import AutoModel, AutoTokenizer

from judge_train_rows import (
    build_rows,
    load_golden_states,
    load_tier_holdout,
    split_train_val,
)

DATA = Path("/home/yurvon/origa-translator/data/judge/judge_train_v62.jsonl")
SNAP = Path(snapshot_download("LiquidAI/d1-2B"))
PKG = Path("/tmp/opencode/lfm-spike/ab/d1pkg")
PKG.mkdir(parents=True, exist_ok=True)
for f in SNAP.glob("*.py"):
    shutil.copy(f, PKG / f.name)
sys.path.insert(0, str(PKG.parent))
from d1pkg.prompt import as_question, render  # noqa: E402

OUT = Path("/home/yurvon/xpu-model-bench/runs/lfm3-ab/d1_2b_judge_v62")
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
TIER_Q = json.loads(
    Path("/home/yurvon/origa-translator/data/judge/tier_question_v6.json").read_text()
)

LANG_NAME = {
    "ru": "Russian",
    "en": "English",
    "vi": "Vietnamese",
    "ko": "Korean",
    "zh-Hans": "Chinese (Simplified)",
    "zh-Hant-TW": "Traditional Chinese (Taiwan)",
}

EPOCHS, BS, ACCUM, LR, WARMUP, SEED, MAXLEN = 1, 4, 4, 1e-4, 0.03, 42, 448
CKPT_EVERY = 1000

random.seed(SEED)
torch.manual_seed(SEED)


def state_of(state, translation, lang):
    return json.dumps(
        {
            "japanese": state,
            "translation": translation,
            "target_locale": f"{lang} ({LANG_NAME.get(lang, lang)})",
        },
        ensure_ascii=False,
    )


def load_training_rows():
    """Leak-guarded rows, shuffled and split; prints the row counts."""
    rows = build_rows(DATA, load_golden_states(), load_tier_holdout())
    train_rows, val_rows = split_train_val(rows)
    print(
        f"rows: train {len(train_rows)} val {len(val_rows)} "
        f"(tier rows: {sum(1 for r in rows if r[0] == 'tier')})",
        flush=True,
    )
    return train_rows, val_rows


def load_tokenizer():
    tok = AutoTokenizer.from_pretrained(MODEL_ID, trust_remote_code=True)
    tok.truncation_side = "left"
    for token in ("Yes", "0", "1", "2"):
        assert len(tok(token, add_special_tokens=False)["input_ids"]) == 1
    return tok


def encode_row(tok, q_faithful, q_tier, row):
    kind, state, translation, lang, completion = row
    q = q_tier if kind == "tier" else q_faithful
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


def lora_targets(base) -> list[str]:
    return [
        n
        for n, m in base.named_modules()
        if n.split(".")[-1]
        in ("q_proj", "k_proj", "v_proj", "out_proj", "in_proj", "w1", "w2", "w3")
        and type(m).__name__ == "Linear"
        and getattr(m, "weight", None) is not None
        and "vision" not in n
    ]


def load_model():
    """Base model plus the LoRA adapter, fresh or resumed; and its resume state."""
    t0 = time.perf_counter()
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
        targets = lora_targets(base)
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
    if ckpts:
        opt.load_state_dict(
            torch.load(ckpts[-1] / "opt.pt", map_location="xpu", weights_only=True)
        )
        torch.xpu.empty_cache()
    return model, opt, ckpts, start_step


def masked_ce(model, ids, labels, attn):
    out = model(input_ids=ids, attention_mask=attn, use_cache=False)
    logits = out.logits if hasattr(out, "logits") else out[0]
    sl = labels[:, 1:]
    m = sl != -100
    return F.cross_entropy(logits[:, :-1, :][m].float(), sl[m])


def make_batches(encoded: list, ckpts: list[Path]) -> tuple[list[list[int]], int]:
    """Length-bucketed batch indexes, shuffled; plus the resume skip count."""
    order = sorted(range(len(encoded)), key=lambda i: len(encoded[i][0]))
    batch_idx = [order[s : s + BS] for s in range(0, len(order), BS)]
    random.Random(12345).shuffle(batch_idx)
    skip_batches = 0
    if ckpts:
        skip_batches = json.loads((ckpts[-1] / "meta.json").read_text())["batches"]
        print(f"RESUME skip {skip_batches} batches", flush=True)
    return batch_idx, skip_batches


def lr_at(step: int, warm: int, steps_total: int) -> float:
    """Warmup then cosine decay at optimizer step `step`."""
    if step < warm:
        return LR * step / max(1, warm)
    p = (step - warm) / max(1, steps_total - warm)
    return LR * 0.5 * (1 + math.cos(math.pi * min(p, 1.0)))


def pad_batch(tok, enc: list) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    ml = max(len(ids) for ids, _ in enc)
    ii = [ids + [tok.pad_token_id] * (ml - len(ids)) for ids, _ in enc]
    ll = [lab + [-100] * (ml - len(lab)) for _, lab in enc]
    aa = [[1] * len(ids) + [0] * (ml - len(ids)) for ids, _ in enc]
    return (
        torch.tensor(ii).to("xpu"),
        torch.tensor(ll).to("xpu"),
        torch.tensor(aa).to("xpu"),
    )


def run_validation(model, tok, val_encoded: list, loss_fn: Callable) -> float:
    """Mean masked loss over the validation rows, in eval mode."""
    model.eval()
    tot, n = 0.0, 0
    with torch.no_grad():
        for s in range(0, len(val_encoded), BS):
            enc = val_encoded[s : s + BS]
            loss = loss_fn(*pad_batch(tok, enc))
            tot += loss.item() * len(enc)
            n += len(enc)
    model.train()
    torch.xpu.empty_cache()
    return tot / n


def save_checkpoint(
    model, opt, step: int, batches_done: int, val_loss: Callable[[], float]
) -> None:
    ck = OUT / f"ckpt_{step:05d}"
    (ck / "adapter").mkdir(parents=True, exist_ok=True)
    model.save_pretrained(ck / "adapter")
    torch.save(opt.state_dict(), ck / "opt.pt")
    (ck / "meta.json").write_text(json.dumps({"step": step, "batches": batches_done}))
    torch.xpu.empty_cache()
    print(f"checkpoint {ck.name} (val_loss {val_loss():.4f})", flush=True)


def train_loop(
    model, opt, tok, encoded, val_encoded, batch_idx, skip_batches, start_step
):
    """The accumulation loop: backward per micro-batch, step every ACCUM."""
    steps_total = math.ceil(len(batch_idx) / ACCUM) * EPOCHS
    warm = int(steps_total * WARMUP)

    def loss_fn(ids, labels, attn):
        return masked_ce(model, ids, labels, attn)

    def val_loss() -> float:
        return run_validation(model, tok, val_encoded, loss_fn)

    step, t0 = start_step, time.perf_counter()
    opt.zero_grad(set_to_none=True)
    micro = 0
    for bi, idxs in enumerate(batch_idx[skip_batches:], start=skip_batches):
        enc = [encoded[i] for i in idxs]
        loss = loss_fn(*pad_batch(tok, enc))
        (loss / ACCUM).backward()
        micro += 1
        batches_done = bi + 1
        if micro == ACCUM or bi + 1 >= len(batch_idx):
            for g in opt.param_groups:
                g["lr"] = lr_at(step, warm, steps_total)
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
                save_checkpoint(model, opt, step, batches_done, val_loss)
    return val_loss


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    train_rows, val_rows = load_training_rows()

    tok = load_tokenizer()
    q_faithful = as_question(FAITHFUL_Q)
    q_tier = as_question(TIER_Q)

    model, opt, ckpts, start_step = load_model()

    encoded = [encode_row(tok, q_faithful, q_tier, r) for r in train_rows]
    print(f"pretokenize done: {len(encoded)}", flush=True)
    val_encoded = [encode_row(tok, q_faithful, q_tier, r) for r in val_rows]

    batch_idx, skip_batches = make_batches(encoded, ckpts)
    val_loss = train_loop(
        model, opt, tok, encoded, val_encoded, batch_idx, skip_batches, start_step
    )

    print(f"FINAL val_loss {val_loss():.4f}", flush=True)
    (OUT / "adapter").mkdir(parents=True, exist_ok=True)
    model.save_pretrained(OUT / "adapter")
    print("saved final adapter", flush=True)


if __name__ == "__main__":
    main()
