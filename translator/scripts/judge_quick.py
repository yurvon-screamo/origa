#!/usr/bin/env python3
"""Quick encoder benchmark: train judge heads on a small set (default 3k),
evaluate on the golden pairs. One run per encoder.

Pooling / format handling:
  qwen3-embedding, jina-v5      -> last-token pooling, plain text
  e5-large-instruct             -> mean pooling, "Instruct+Query" state, plain candidate
  granite-embedding (BERT-arch) -> mean pooling, plain text

Phases: load the encoder (EncoderEmbedder), embed the corpus once,
pack rows into tensors, train the heads, evaluate on the golden pairs.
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

DATA = Path("/home/yurvon/origa-translator/data/judge")
EPOCHS = 5
LR = 3e-4
SEED = 5
BATCH = 256

ENCODERS = {
    "qwen": ("Qwen/Qwen3-Embedding-0.6B", "qwen_ins"),
    "e5": ("intfloat/multilingual-e5-large-instruct", "e5"),
    "jina": ("jinaai/jina-embeddings-v5-text-small-text-matching", "last"),
    "granite": ("ibm-granite/granite-embedding-311m-multilingual-r2", "mean"),
    "granite97": ("ibm-granite/granite-embedding-97m-multilingual-r2", "mean"),
    "e5base": ("intfloat/multilingual-e5-base", "e5base"),
    "e5small": ("intfloat/multilingual-e5-small", "e5base"),
    "gemma": ("google/gemma-4-E2B-it", "last"),
}

E5Q = (
    "Instruct: Given a Japanese sentence, select its correct translation "
    "among candidates\nQuery: {t}"
)
QWQ = (
    "Instruct: Given a Japanese sentence, select its correct translation "
    "among candidates\nQuery:{t}"
)


class Heads(nn.Module):
    def __init__(self, dim):
        super().__init__()
        self.s = nn.Sequential(nn.Linear(dim, 256), nn.GELU(), nn.Linear(256, 256))
        self.a = nn.Sequential(nn.Linear(dim, 256), nn.GELU(), nn.Linear(256, 256))

    def forward(self, sv, avs):
        zq = F.normalize(self.s(sv), dim=-1)
        zc = F.normalize(self.a(avs.reshape(-1, avs.shape[-1])), dim=-1).view(
            avs.shape[0], avs.shape[1], -1
        )
        return torch.einsum("bd,bkd->bk", zq, zc)


def park_gemma_towers(model) -> None:
    """Vision/audio towers of a gemma model do not belong on the XPU."""
    for name in ("vision_tower", "audio_tower"):
        for holder in (model, getattr(model, "model", None)):
            tower = getattr(holder, name, None) if holder is not None else None
            if tower is not None:
                tower.to("cpu")
                break


def load_encoder_model(encoder_name: str, model_id: str):
    if encoder_name == "gemma":
        model = AutoModel.from_pretrained(
            model_id, torch_dtype=torch.bfloat16, device_map={"": "xpu"}
        ).eval()
        park_gemma_towers(model)
        return model
    try:
        return AutoModel.from_pretrained(
            model_id, dtype=torch.bfloat16, device_map={"": "xpu"}
        ).eval()
    except TypeError:  # transformers regression: dtype kwarg rejected by XLMRoberta
        return AutoModel.from_pretrained(model_id).to(torch.bfloat16).to("xpu").eval()


def format_for_encoder(text: str, is_state: bool, mode: str) -> str:
    """The instruction/prefix form of one text for this encoder's mode."""
    if mode == "e5" and is_state:
        return E5Q.format(t=text)
    if mode == "e5base":
        return ("query: " if is_state else "passage: ") + text
    if mode == "qwen_ins" and is_state:
        return QWQ.format(t=text)
    return text


def pool_hidden(hidden, enc, mode: str):
    """One embedding per row from the last hidden state, L2-normalized."""
    if mode in ("last", "qwen_ins"):
        idx = enc["attention_mask"].sum(1) - 1
        vecs = hidden[torch.arange(len(idx)), idx]
    elif mode == "cls":
        vecs = hidden[:, 0]
    else:  # mean
        m = enc["attention_mask"].unsqueeze(-1).to(hidden.dtype)
        vecs = (hidden * m).sum(1) / m.sum(1).clamp(min=1)
    # L2: raw norms (30-90+) explode heads
    return F.normalize(vecs.float(), dim=-1)


class EncoderEmbedder:
    """One loaded encoder model: formats texts and embeds them in chunks."""

    def __init__(self, encoder_name: str):
        self.model_id, self.mode = ENCODERS[encoder_name]
        self.tok = AutoTokenizer.from_pretrained(self.model_id)
        self.model = load_encoder_model(encoder_name, self.model_id)

    @torch.no_grad()
    def embed(self, texts, is_state):
        out = []
        for s in range(0, len(texts), 32):
            chunk = [
                format_for_encoder(t, is_state, self.mode) for t in texts[s : s + 32]
            ]
            enc = self.tok(
                chunk,
                return_tensors="pt",
                padding=True,
                truncation=True,
                max_length=512,
            ).to("xpu")
            hidden = self.model(**enc).last_hidden_state
            vecs = pool_hidden(hidden, enc, self.mode)
            out += [v.cpu().numpy() for v in vecs]
        return out


def load_rows(args, rng: random.Random):
    train = [
        json.loads(line) for line in open(DATA / args.train_file, encoding="utf-8")
    ]
    rng.shuffle(train)
    train = train[: args.train_n]
    golden = [
        json.loads(line) for line in open(DATA / args.golden_file, encoding="utf-8")
    ]
    print(f"[{args.encoder}] train {len(train)} | golden {len(golden)}", flush=True)
    return train, golden


def candidate_texts(train: list[dict]) -> tuple[list[str], list[str]]:
    """All states and all candidate translations of the training rows."""
    states, cand_texts = [], []
    for r in train:
        states.append(r["state"])
        cand_texts += [r["positive"], *r["negatives"]]
    return states, cand_texts


class CorpusEmbeddings:
    """Every text of the run embedded once, keyed by the text itself."""

    def __init__(
        self, embedder: EncoderEmbedder, train: list[dict], golden: list[dict]
    ):
        t0 = time.perf_counter()
        states, cand_texts = candidate_texts(train)
        g_states = [r["state"] for r in golden]
        g_good = [r["good"] for r in golden]
        g_bad = [r["bad"] for r in golden]

        self.state_vecs = {t: v for t, v in zip(states, embedder.embed(states, True))}
        self.cand_vecs = {
            t: v for t, v in zip(cand_texts, embedder.embed(cand_texts, False))
        }
        self.golden_state_vecs = {
            t: v for t, v in zip(g_states, embedder.embed(g_states, True))
        }
        self.golden_good_vecs = {
            t: v for t, v in zip(g_good, embedder.embed(g_good, False))
        }
        self.golden_bad_vecs = {
            t: v for t, v in zip(g_bad, embedder.embed(g_bad, False))
        }
        print(f"embedded in {time.perf_counter() - t0:.0f}s", flush=True)
        self.dim = len(next(iter(self.cand_vecs.values())))


def pack_rows(rows: list[dict], embeddings: CorpusEmbeddings):
    """Rows -> (state, candidates padded, mask) tensors for head training."""
    svs, avs, msk = [], [], []

    def T(x):
        return torch.from_numpy(np.asarray(x))

    for r in rows:
        cands = [r["positive"]] + r["negatives"]
        svs.append(T(embeddings.state_vecs[r["state"]]))
        avs.append(torch.stack([T(embeddings.cand_vecs[c]) for c in cands]))
        msk.append(torch.tensor([True] * len(cands)))
    K = max(x.shape[0] for x in avs)
    avs = torch.stack([F.pad(x, (0, 0, 0, K - x.shape[0])) for x in avs])
    msk = torch.stack([F.pad(m, (0, K - m.shape[0]), value=False) for m in msk])
    return torch.stack(svs).float(), avs.float(), msk


def train_heads(dim: int, packed) -> Heads:
    hs = Heads(dim)
    opt = torch.optim.AdamW(hs.parameters(), lr=LR, weight_decay=0.01)
    for ep in range(1, EPOCHS + 1):
        idx = torch.randperm(len(packed[0]))
        tot = 0.0
        for s in range(0, len(idx), BATCH):
            b = idx[s : s + BATCH]
            sv, av, msk = packed[0][b], packed[1][b], packed[2][b]
            sc = hs(sv, av).masked_fill(~msk, -1e9) / 0.07
            loss = F.cross_entropy(sc, sv.new_zeros(len(b)).long())
            opt.zero_grad()
            loss.backward()
            opt.step()
            tot += loss.item() * len(b)
        print(f"  epoch {ep}: loss={tot / len(packed[0]):.4f}", flush=True)
    return hs


def evaluate_golden(
    hs: Heads, golden: list[dict], embeddings: CorpusEmbeddings
) -> dict:
    """Golden accuracy per pair type: good scored above bad."""
    hs.eval()
    ok_by_type: dict[str, list[bool]] = {}
    with torch.no_grad():
        for r in golden:
            sv = torch.from_numpy(embeddings.golden_state_vecs[r["state"]]).unsqueeze(0)
            av = torch.stack(
                [
                    torch.from_numpy(embeddings.golden_good_vecs[r["good"]]),
                    torch.from_numpy(embeddings.golden_bad_vecs[r["bad"]]),
                ]
            ).unsqueeze(0)
            sc = hs(sv, av)[0]
            good = sc[0].item() > sc[1].item()
            ok_by_type.setdefault(r["type"], []).append(good)
    return ok_by_type


def print_golden_report(encoder_name: str, ok_by_type: dict) -> None:
    total = [v for vs in ok_by_type.values() for v in vs]
    print(f"\n=== [{encoder_name}] GOLDEN: {sum(total)}/{len(total)} ===", flush=True)
    for t, vs in sorted(ok_by_type.items()):
        print(f"  {t:<18} {sum(vs)}/{len(vs)}")
    hard = [
        v
        for t, vs in ok_by_type.items()
        if t not in ("cross_locale", "jp_echo", "truncate", "blind_soft")
        for v in vs
    ]
    print(f"  HARD-subset: {sum(hard)}/{len(hard)}", flush=True)


def parse_args():
    ap = argparse.ArgumentParser()
    ap.add_argument("--encoder", required=True, choices=ENCODERS)
    ap.add_argument("--train-n", type=int, default=3000)
    ap.add_argument("--train-file", default="judge_train_v3.jsonl")
    ap.add_argument("--golden-file", default="golden_pairs.jsonl")
    ap.add_argument("--save-heads", action="store_true")
    return ap.parse_args()


def main():
    a = parse_args()
    torch.manual_seed(SEED)
    rng = random.Random(SEED)

    embedder = EncoderEmbedder(a.encoder)
    train, golden = load_rows(a, rng)
    embeddings = CorpusEmbeddings(embedder, train, golden)

    hs = train_heads(embeddings.dim, pack_rows(train, embeddings))
    ok_by_type = evaluate_golden(hs, golden, embeddings)
    print_golden_report(a.encoder, ok_by_type)

    if a.save_heads:
        torch.save(
            {
                "heads": hs.state_dict(),
                "dim": embeddings.dim,
                "encoder": embedder.model_id,
                "pooling": embedder.mode,
            },
            f"judge_heads_{a.encoder}_full.pt",
        )
        print(f"saved judge_heads_{a.encoder}_full.pt", flush=True)


if __name__ == "__main__":
    main()
