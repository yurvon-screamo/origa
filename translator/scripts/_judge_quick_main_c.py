"""Part of judge_quick.py: _main_part_21, extracted without behavior change (uwuwu#3493)."""

import time
import torch
import numpy as np
import torch.nn.functional as F
from _judge_quick_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    Heads,  # noqa: F401
)

EPOCHS = 5

LR = 3e-4


def _main_part_21(CV, t0, train, SV):
    print(f"embedded in {time.perf_counter() - t0:.0f}s", flush=True)
    dim = len(next(iter(CV.values())))

    def pack(rows):
        svs, avs, msk = [], [], []
        T = lambda x: torch.from_numpy(np.asarray(x))  # noqa: E731
        for r in rows:
            cands = [r["positive"]] + r["negatives"]
            svs.append(T(SV[r["state"]]))
            avs.append(torch.stack([T(CV[c]) for c in cands]))
            msk.append(torch.tensor([True] * len(cands)))
        K = max(x.shape[0] for x in avs)
        avs = torch.stack([F.pad(x, (0, 0, 0, K - x.shape[0])) for x in avs])
        msk = torch.stack([F.pad(m, (0, K - m.shape[0]), value=False) for m in msk])
        return torch.stack(svs).float(), avs.float(), msk

    TR = pack(train)
    hs = Heads(dim)
    opt = torch.optim.AdamW(hs.parameters(), lr=LR, weight_decay=0.01)
    for ep in range(1, EPOCHS + 1):
        idx = torch.randperm(len(TR[0]))
        tot = 0.0
        for s in range(0, len(idx), 256):
            b = idx[s : s + 256]
            sv, av, msk = TR[0][b], TR[1][b], TR[2][b]
            sc = hs(sv, av).masked_fill(~msk, -1e9) / 0.07
            loss = F.cross_entropy(sc, sv.new_zeros(len(b)).long())
            opt.zero_grad()
            loss.backward()
            opt.step()
            tot += loss.item() * len(b)
        print(f"  epoch {ep}: loss={tot / len(TR[0]):.4f}", flush=True)
    hs.eval()
    return (av, dim, hs, sc, sv)
