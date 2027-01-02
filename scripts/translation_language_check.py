"""Language detection and quality flags for generated translations.

detect_language guesses ru/vi/ko/ja/en from script shares, the way the
generation loop needs it: a translation in the wrong script is retried
in Japanese, and whatever still misses is flagged, not trusted.
translation_flags is the algorithmic checklist over one generation
(empty, source copy, wrong detected language, heavy latin admixture
in ru/ko). Pure text functions, no model or network calls.
"""

from __future__ import annotations

import re

RE_HANGUL = re.compile(r"[가-힣]")
RE_CYR = re.compile(r"[А-ЯЁа-яё]")
RE_KANA = re.compile(r"[ひ-んア-ンー]")
RE_CJK = re.compile(r"[一-龥]")
RE_LATIN = re.compile(r"[A-Za-z]")
RE_VI_MARK = re.compile(
    r"[ăâêôơưđĂÂÊÔƠƯĐ]|[áàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ]"
)
RE_LATIN_WORD = re.compile(r"[A-Za-z]{2,}")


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


def translation_flags(gen: str, source_x: str, lang: str) -> list[str]:
    """Algorithmic quality flags over one generation, in report order."""
    flags: list[str] = []
    if not gen:
        flags.append("empty")
    if gen.strip() == source_x.strip():
        flags.append("equals_ja")
    det = detect_language(gen)
    if det != lang:
        flags.append(f"lang:{det}")
    if lang in ("ru", "ko"):
        # Vietnamese IS latin script; for ru/ko flag heavy latin
        # admixtures (names/brands below the threshold are fine).
        if len(RE_LATIN_WORD.findall(gen)) >= 3:
            flags.append("latin_mix")
    return flags
