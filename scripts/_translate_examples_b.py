"""Part of translate_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import requests
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _translate_examples_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    RE_HANGUL,  # noqa: F401
    RE_CYR,  # noqa: F401
    RE_KANA,  # noqa: F401
    RE_CJK,  # noqa: F401
    RE_LATIN,  # noqa: F401
    RE_VI_MARK,  # noqa: F401
    detect_language,  # noqa: F401
    Heads,  # noqa: F401
)

TR_URL = "http://127.0.0.1:8091/v1/chat/completions"

SYS_EN = "You are a skilled Japanese translator. Translate the sentence accurately and naturally."

SYS_JA = "あなたは熟練した日本語翻訳者です。文を正確かつ自然に翻訳してください。"

INSTR_EN = "Translate the following Japanese sentence into {lname}:\n{x}"

INSTR_JA = {
    "vi": "次の日本語の文をベトナム語に翻訳してください:\n{x}",
    "ru": "次の日本語の文をロシア語に翻訳してください:\n{x}",
    "ko": "次の日本語の文を韓国語に翻訳してください:\n{x}",
}

LNAME = {"vi": "Vietnamese", "ru": "Russian", "ko": "Korean"}


def gen_one(x: str, lang: str) -> tuple[str, bool, int]:
    """Generate + language check + JA-retry. Returns (text, lang_ok, retries)."""

    def call(system: str, instr: str) -> str:
        r = requests.post(
            TR_URL,
            json={
                "model": "tr600k",
                "messages": [
                    {"role": "system", "content": system},
                    {"role": "user", "content": instr},
                ],
                "temperature": 0.0,
                "max_tokens": 200,
            },
            timeout=180,
        )
        r.raise_for_status()
        return r.json()["choices"][0]["message"]["content"].strip()

    out = call(SYS_EN, INSTR_EN.format(lname=LNAME[lang], x=x))
    retries = 0
    if detect_language(out) != lang:
        out2 = call(SYS_JA, INSTR_JA[lang].format(x=x))
        retries = 1
        if detect_language(out2) == lang or len(out2) > len(out):
            out = out2
    return out, detect_language(out) == lang, retries
