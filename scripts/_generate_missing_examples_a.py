"""Part of generate_missing_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import os
import re
from pathlib import Path


def atomic_write(path: Path, payload: str) -> None:
    """Write via tmp + os.replace so an interrupted run never leaves a
    half-written chunk or index behind (chunks and index must never
    desync: readers locate rows by sid → chunk)."""
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(payload, encoding="utf-8")
    os.replace(tmp, path)


def word_offsets(ja: str, word: str) -> tuple[int, int]:
    """Char offsets of the word (or its dictionary-stem form for
    conjugated usages) inside the sentence; (-1, -1) when unlocated.
    Python string indices are already code points, so `index` is the
    char offset directly. Stem matching is restricted to stems of 2+
    chars: a single-char stem (出, 買…) matches unrelated words (出る vs
    出す) and would mislocate the highlight — such sentences are better
    rejected by the gate."""
    if word and word in ja:
        start = ja.index(word)
        return start, start + len(word)
    stem = word[:-1] if len(word) > 2 else ""
    if stem and stem in ja:
        start = ja.index(stem)
        return start, start + len(stem)
    return -1, -1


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
