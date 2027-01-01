"""Part of judge_quick.py: _main_part_13, extracted without behavior change (uwuwu#3493)."""
import json
from pathlib import Path
import torch
import torch.nn.functional as F

DATA = Path("/home/yurvon/origa-translator/data/judge")

def _main_part_13(a, tok, model, mode, E5Q):
    QWQ = (
        "Instruct: Given a Japanese sentence, select its correct translation "
        "among candidates\nQuery:{t}"
    )
    def embed(texts, is_state):
        out = []
        for s in range(0, len(texts), 32):
            chunk = []
            for t in texts[s : s + 32]:
                if mode == "e5" and is_state:
                    t = E5Q.format(t=t)
                elif mode == "e5base":
                    t = ("query: " if is_state else "passage: ") + t
                elif mode == "qwen_ins" and is_state:
                    t = QWQ.format(t=t)
                chunk.append(t)
            enc = tok(
                chunk,
                return_tensors="pt",
                padding=True,
                truncation=True,
                max_length=512,
            ).to("xpu")
            h = model(**enc).last_hidden_state
            if mode in ("last", "qwen_ins"):
                idx = enc["attention_mask"].sum(1) - 1
                vecs = h[torch.arange(len(idx)), idx]
            elif mode == "cls":
                vecs = h[:, 0]
            else:  # mean
                m = enc["attention_mask"].unsqueeze(-1).to(h.dtype)
                vecs = (h * m).sum(1) / m.sum(1).clamp(min=1)
            vecs = F.normalize(
                vecs.float(), dim=-1
            )  # L2: raw norms (30-90+) explode heads
            out += [v.cpu().numpy() for v in vecs]
        return out
    train = [json.loads(line) for line in open(DATA / a.train_file, encoding="utf-8")]
    return (embed, line, train)
