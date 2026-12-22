#!/usr/bin/env python3
"""Pure text normalisation shared by the Ollama ASR control (uwuwu#2035).

The Ollama HTTP dependency lives in ``asr_gate.py``; this module is importable
in CI without network or audio dependencies. The long-vowel mark is expanded
to the vowel row of the preceding kana, so ``いっつー`` and ``いっつう`` compare
equal instead of producing a false mismatch.
"""

from __future__ import annotations

import re
import unicodedata
from pathlib import Path

SMALL_KANA = frozenset("ゃゅょゎぁぃぅぇぉ")
DIGITS = "零一二三四五六七八九"
KATA_START, KATA_END = 0x30A1, 0x30F6
VOICING = (
    ("ほ", "ぼ"),
    ("ひ", "び"),
    ("は", "ば"),
    ("こ", "ご"),
    ("た", "だ"),
    ("き", "ぎ"),
    ("し", "じ"),
    ("す", "ず"),
)
MAX_CANDIDATES = 20_000
# A long-vowel mark continues the vowel row of the preceding kana. Dropping it
# made `いっつー` miss `いっつう`; expanding it keeps both forms comparable.
VOWEL_OF = {
    char: vowel
    for row, vowel in (
        ("あかさたなはまやらわ", "あ"),
        ("いきしちにひみり", "い"),
        ("うくすつぬふむゆる", "う"),
        ("えけせてねへめれ", "え"),
        ("おこそとのほもよろ", "お"),
    )
    for char in row
}


def load_furigana(path: Path) -> dict[str, set[str]]:
    """written form -> all kana readings from the CDN corpus."""
    result: dict[str, set[str]] = {}
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        parts = line.split("|")
        if len(parts) >= 2:
            result.setdefault(parts[0], set()).add(parts[1])
    return result


def kana(value: str) -> str:
    """Katakana -> hiragana; expand the long-vowel mark to its row vowel."""
    out: list[str] = []
    for char in value:
        code = ord(char)
        base = chr(code - 0x60) if KATA_START <= code <= KATA_END else char
        if base == "ー":
            if out:
                out.append(VOWEL_OF.get(out[-1], "ー"))
            continue
        out.append(base)
    return "".join(out)


def number_to_kanji(number: int) -> str:
    if number < 10:
        return DIGITS[number]
    tens = "" if number < 20 else DIGITS[number // 10]
    ones = DIGITS[number % 10] if number % 10 else ""
    return tens + "十" + ones


def strip_noise(transcript: str) -> str:
    """Drop ASR decorations (brackets, pipes, latin notes), keep speech text.

    Granite writes ``|３本|`` or ``（２人）`` for a clean reading. Letting those
    characters into ``normalise`` marks a correct reading as a miss; the report
    keeps the raw transcript, matching uses this cleaned form.
    """
    text = unicodedata.normalize("NFKC", transcript)
    return re.sub(r"[^\u3040-\u30ff\u3400-\u9fff0-9]", "", text)


def normalise(transcript: str) -> str:
    """Strip decorations, NFKC, digits -> kanji numerals, kana fold, punctuation."""
    text = strip_noise(transcript).strip().strip("。、.!?")
    out: list[str] = []
    digits = ""
    for char in text:
        if char.isdigit():
            digits += char
            continue
        if digits:
            out.append(number_to_kanji(int(digits)))
            digits = ""
        out.append(char)
    if digits:
        out.append(number_to_kanji(int(digits)))
    return kana("".join(out))


def voicing_variants(value: str) -> set[str]:
    variants = {value}
    for plain, voiced in VOICING:
        for source, target in ((plain, voiced), (voiced, plain)):
            variants.add(value.replace(source, target))
    return variants


def token_readings(token: str, furigana: dict[str, set[str]]) -> set[str]:
    readings = set(furigana.get(token, ()))
    if token and all("\u3040" <= char <= "\u30ff" for char in token):
        readings.add(kana(token))
    return readings


def attested_readings(text: str, furigana: dict[str, set[str]]) -> set[str]:
    """Readings the dictionary attests for a written form.

    A whole-word entry is authoritative when present; otherwise two-token
    and per-character lookups are recombined without the gemination
    insertions, which are matching tolerance, not attested readings.
    """
    if text in furigana:
        return set(furigana[text])
    return recombined_candidates(text, furigana, include_geminated=False)


def matches_reading(
    expected: str, transcript: str, furigana: dict[str, set[str]]
) -> bool:
    """True only when the transcript verifies the expected kana reading.

    A kana transcript must equal the expected reading (rendaku tolerated).
    A kanji/digit transcript verifies the reading only when every reading
    attested for that written form is the expected one (modulo rendaku):
    an ambiguous written form such as `七人` — attested both as
    `しちにん` and `ななにん` — cannot tell which reading was spoken, so
    ASR writing `7人` must not credit either reading (uwuwu#2996).
    """
    want = kana(expected)
    text = normalise(transcript)
    if not text:
        return False
    if text == want:
        return True
    readings = attested_readings(text, furigana)
    return bool(readings) and all(
        want in voicing_variants(kana(reading)) for reading in readings
    )


def recombined_candidates(
    text: str, furigana: dict[str, set[str]], *, include_geminated: bool = True
) -> set[str]:
    """Two-token and per-character dictionary readings of a written form."""
    candidates: set[str] = set()
    for split in range(1, len(text)):
        for left in token_readings(text[:split], furigana):
            for right in token_readings(text[split:], furigana):
                candidates.add(left + right)
                if include_geminated:
                    candidates.add(left + "っ" + right)
    candidates |= per_char_candidates(text, furigana)
    return candidates


def per_char_candidates(text: str, furigana: dict[str, set[str]]) -> set[str]:
    """Per-character dictionary readings; empty when any char is unknown."""
    per_char: list[set[str]] = []
    for char in text:
        readings = token_readings(char, furigana)
        if not readings:
            return set()
        per_char.append(readings)
    if not per_char:
        return set()
    acc = {""}
    for readings in per_char:
        acc = {a + b for a in acc for b in readings}
        if len(acc) > MAX_CANDIDATES:
            break
    return acc
