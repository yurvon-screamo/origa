"""Part of judge_quick.py, extracted without behavior change (uwuwu#3493)."""

import torch
import torch.nn as nn
import torch.nn.functional as F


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
