"""Part of translate_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
import torch
import torch.nn.functional as F

RE_HANGUL = re.compile(r"[가-힣]")

RE_CYR = re.compile(r"[А-ЯЁа-яё]")

RE_KANA = re.compile(r"[ひ-んア-ンー]")

RE_CJK = re.compile(r"[一-龥]")

RE_LATIN = re.compile(r"[A-Za-z]")

RE_VI_MARK = re.compile(
    r"[ăâêôơưđĂÂÊÔƠƯĐ]|[áàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ]"
)


def detect_language(text: str) -> str:
    t = (text or "").strip()
    if not t:
        return "empty"
    n = max(len(t), 1)
    c = {
        "ko": len(RE_HANGUL.findall(t)),
        "ru": len(RE_CYR.findall(t)),
        "ja": len(RE_KANA.findall(t)) + len(RE_CJK.findall(t)),
        "vi": len(RE_VI_MARK.findall(t)),
        "en": len(RE_LATIN.findall(t)),
    }
    for k in ("ko", "ru", "ja", "vi"):
        if c[k] / n >= 0.25:
            return k
    if c["vi"] >= 2:
        return "vi"
    return "en" if c["en"] / n >= 0.5 else "other"


class Heads(torch.nn.Module):
    """Judge v3 heads: query (ja state) x passage (translation) cosine."""

    def __init__(self, dim):
        super().__init__()
        self.s = torch.nn.Sequential(
            torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256)
        )
        self.a = torch.nn.Sequential(
            torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256)
        )

    def forward(self, sv, av):
        zq = F.normalize(self.s(sv), dim=-1)
        zc = F.normalize(self.a(av), dim=-1)
        return (zq * zc).sum(-1)
