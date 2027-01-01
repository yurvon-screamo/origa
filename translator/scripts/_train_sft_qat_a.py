"""Part of train_sft_qat.py, extracted without behavior change (uwuwu#3493)."""

import json
import math
import random
import time
from pathlib import Path
import torch

MAXLEN = 256


def load_jsonl(p: Path) -> list[dict]:
    return [json.loads(line) for line in open(p, encoding="utf-8")]


def encode_example(tok, messages):
    full = tok.apply_chat_template(messages, tokenize=False)
    ids = tok(full, truncation=True, max_length=MAXLEN, add_special_tokens=False)[
        "input_ids"
    ]
    prefix = tok.apply_chat_template(
        messages[:-1], tokenize=False, add_generation_prompt=True
    )
    plen = len(
        tok(prefix, truncation=True, max_length=MAXLEN, add_special_tokens=False)[
            "input_ids"
        ]
    )
    labels = [-100] * min(plen, len(ids)) + ids[min(plen, len(ids)) :]
    return ids, labels


class Batcher:
    """Deterministic order (own RNG seed) for auto-resume; optional pre-encoding."""

    def __init__(self, rows, tok, bs, shuffle=True, pretokenize=False, skip_rows=0):
        self.rows, self.tok, self.bs, self.shuffle = rows, tok, bs, shuffle
        self.skip_rows = min(skip_rows, len(rows))
        if pretokenize:
            t0 = time.perf_counter()
            self.enc = [encode_example(tok, r["messages"]) for r in rows]
            print(
                f"pretokenize: {len(rows)} rows in {time.perf_counter() - t0:.1f}s",
                flush=True,
            )
        else:
            self.enc = None

    def epoch(self):
        order = list(range(len(self.rows)))
        if self.shuffle:
            random.Random(12345).shuffle(
                order
            )  # fixed independent seed -> reproducible
        order = order[self.skip_rows :] if self.skip_rows else order
        for s in range(0, len(order), self.bs):
            batch = [self.rows[i] for i in order[s : s + self.bs]]
            enc = [
                self.enc[i]
                if self.enc is not None
                else encode_example(self.tok, r["messages"])
                for i, r in zip(order[s : s + self.bs], batch)
            ]
            ml = max(len(ids) for ids, _ in enc)
            input_ids, labels, attn = [], [], []
            for ids, labels_ in enc:
                pad = ml - len(ids)
                input_ids.append(ids + [self.tok.pad_token_id] * pad)
                labels.append(labels_ + [-100] * pad)
                attn.append([1] * len(ids) + [0] * pad)
            yield (torch.tensor(input_ids), torch.tensor(labels), torch.tensor(attn))

    def __len__(self):
        return math.ceil((len(self.rows) - self.skip_rows) / self.bs)

    def __iter__(self):
        return self.epoch()
