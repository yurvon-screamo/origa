"""HTTP clients of the translation run: the vLLM translator and e5b.

gen_one is the production recipe: greedy generation with the EN
instruction and the locale name, a language-routing check, and a
Japanese-instruction retry when the first attempt lands in the wrong
language (the longer retry wins ties). embed batches texts through
the embeddings server with the judge's query:/passage: prefixes.
"""

from __future__ import annotations

import numpy as np
import requests

from translation_language_check import detect_language

TR_URL = "http://127.0.0.1:8091/v1/chat/completions"
EMB_URL = "http://127.0.0.1:8090/v1/embeddings"

SYS_EN = "You are a skilled Japanese translator. Translate the sentence accurately and naturally."
SYS_JA = "あなたは熟練した日本語翻訳者です。文を正確かつ自然に翻訳してください。"
INSTR_EN = "Translate the following Japanese sentence into {lname}:\n{x}"
INSTR_JA = {
    "vi": "次の日本語の文をベトナム語に翻訳してください:\n{x}",
    "ru": "次の日本語の文をロシア語に翻訳してください:\n{x}",
    "ko": "次の日本語の文を韓国語に翻訳してください:\n{x}",
}
LNAME = {"vi": "Vietnamese", "ru": "Russian", "ko": "Korean"}


def _chat(system: str, instr: str) -> str:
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


def gen_one(x: str, lang: str) -> tuple[str, bool, int]:
    """Generate + language check + JA-retry. Returns (text, lang_ok, retries)."""
    out = _chat(SYS_EN, INSTR_EN.format(lname=LNAME[lang], x=x))
    retries = 0
    if detect_language(out) != lang:
        out2 = _chat(SYS_JA, INSTR_JA[lang].format(x=x))
        retries = 1
        if detect_language(out2) == lang or len(out2) > len(out):
            out = out2
    return out, detect_language(out) == lang, retries


def embed(texts: list[str], prefix: str) -> dict[str, np.ndarray]:
    """e5b embeddings with the judge-v3 `query:`/`passage:` prefixes."""
    out: dict[str, np.ndarray] = {}
    for s in range(0, len(texts), 64):
        chunk = texts[s : s + 64]
        payload = [(prefix + t)[:1000] for t in chunk]
        r = requests.post(EMB_URL, json={"model": "e5b", "input": payload}, timeout=600)
        r.raise_for_status()
        for t, item in zip(chunk, r.json()["data"]):
            out[t] = np.asarray(item["embedding"], dtype=np.float32)
    return out
