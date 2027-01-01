"""Part of generate_missing_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import requests

TR_URL = "http://127.0.0.1:8091/v1/chat/completions"


def call_chat(system: str, user: str, temperature: float = 0.0) -> str:
    r = requests.post(
        TR_URL,
        json={
            "model": "tr600k",
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "temperature": temperature,
            "max_tokens": 160,
        },
        timeout=180,
    )
    r.raise_for_status()
    return r.json()["choices"][0]["message"]["content"].strip()


def translate_one(ja: str, lang: str) -> str:
    sys_en = (
        "You are a skilled Japanese translator. Translate the "
        "sentence accurately and naturally."
    )
    instr = {
        "ru": f"次の日本語の文をロシア語に翻訳してください:\n{ja}",
        "vi": f"次の日本語の文をベトナム語に翻訳してください:\n{ja}",
        "ko": f"次の日本語の文を韓国語に翻訳してください:\n{ja}",
    }[lang]
    return call_chat(sys_en, instr)
