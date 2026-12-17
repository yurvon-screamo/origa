#!/usr/bin/env python3
"""Stage-3 filler for issue #528: generate textbook-style examples for
popular words that the Tanaka/Tatoeba corpus does not cover, then translate
them (ru/vi/ko) through the same tr600k pipeline as translate_examples.py.

Runs AFTER build_examples.py + translate_examples.py: appends new sentences
to cdn/examples/data/ (sid continuation) and patches index.json with refs
for the previously uncovered words. Deterministic per-model-output; ids are
stable because the filler only appends.

Usage: python scripts/generate_missing_examples.py
Requires vLLM tr600k on :8091 (translator) — the judge is not used here:
algorithmic checks only (ja language, word present, length, sentence end).
"""

from __future__ import annotations

import json
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests
from _cdn_corpus import corpus_dir
from build_examples import CHUNK_SIZE, index_self_hash

REPO = Path(__file__).resolve().parent.parent
DATA = corpus_dir() / "examples" / "data"
INDEX = corpus_dir() / "examples" / "index.json"
TR_URL = "http://127.0.0.1:8091/v1/chat/completions"
LOCALES = ("ru", "vi", "ko")


def atomic_write(path: Path, payload: str) -> None:
    """Write via tmp + os.replace so an interrupted run never leaves a
    half-written chunk or index behind (chunks and index must never
    desync: readers locate rows by sid → chunk)."""
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(payload, encoding="utf-8")
    os.replace(tmp, path)


def write_corpus(
    data_dir: Path, index_path: Path, all_rows: list[dict], index: dict
) -> None:
    """Rewrite chunks + index after generation appended rows.

    Chunks are grouped by sid range (``row["i"] // CHUNK_SIZE``), mirroring
    build_examples.py: the client locates a row in file ``sid // 1000``, so
    slicing the flat row list by position would strand rows in wrong files
    whenever the sid space has gaps (dedup holes). Rows are sorted by ``i``
    inside each chunk; chunk files no row maps to are removed (the builder
    wipes stale chunks the same way). The index gets ``s`` = row count and
    a recomputed self-hash via the shared build_examples recipe.
    """
    chunks_map: dict[int, list[dict]] = {}
    for row in all_rows:
        chunks_map.setdefault(row["i"] // CHUNK_SIZE, []).append(row)
    for stale in data_dir.glob("s*.json"):
        try:
            cn = int(stale.stem[1:])
        except ValueError:
            continue
        if cn not in chunks_map:
            stale.unlink()
    for cn in sorted(chunks_map):
        chunk = sorted(chunks_map[cn], key=lambda r: r["i"])
        atomic_write(
            data_dir / f"s{cn:04d}.json",
            json.dumps(chunk, ensure_ascii=False, separators=(",", ":")),
        )
    index["s"] = len(all_rows)
    index["h"] = index_self_hash(index)
    atomic_write(
        index_path,
        json.dumps(index, ensure_ascii=False, sort_keys=True, separators=(",", ":")),
    )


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


GEN_SYS = (
    "You are a Japanese teacher writing textbook example sentences. "
    "Write ONE short, simple, self-contained Japanese sentence that uses "
    "the given word naturally. JLPT-appropriate grammar and vocabulary "
    "only. End with 。 Do not add explanations."
)
GEN_INSTR = (
    "Word: {word}\n"
    "Write one textbook example sentence (JLPT {level} level) using this "
    "word. Only the sentence, nothing else."
)

RE_HANGUL = re.compile(r"[가-힣]")
RE_CYR = re.compile(r"[А-ЯЁа-яё]")
RE_KANA = re.compile(r"[ひ-んア-ンー]")
RE_CJK = re.compile(r"[一-龥]")
RE_LATIN = re.compile(r"[A-Za-z]")
RE_VI_MARK = re.compile(
    r"[ăâêôơưđĂÂÊÔƠƯĐ]|[áàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ]"
)
SENT_END = ("。", "？", "！")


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


def main() -> int:
    index = json.loads(INDEX.read_text(encoding="utf-8"))
    words: dict[str, dict] = index["words"]

    # popular vocabulary = union of all well_known_set files; the filler
    # targets words that build_examples.py left out of the index entirely.
    popular: set[str] = set()
    level_by_word: dict[str, str] = {}
    for sf in sorted((corpus_dir() / "well_known_set").rglob("*.json")):
        try:
            d = json.loads(sf.read_text(encoding="utf-8"))
        except Exception:
            continue
        if isinstance(d, dict) and isinstance(d.get("words"), list):
            for w in d["words"]:
                popular.add(w)
                level_by_word.setdefault(w, d.get("level", "N3"))

    # existing sentence count = next sid base
    files = sorted(DATA.glob("s*.json"))
    rows_by_file: dict[Path, list] = {}
    max_sid = -1
    for f in files:
        part = json.loads(f.read_text(encoding="utf-8"))
        rows_by_file[f] = part
        for r in part:
            max_sid = max(max_sid, r["i"])

    # words absent from the index = no examples yet
    holes = sorted(popular - set(words))
    print(f"words without examples: {len(holes)}", flush=True)

    next_sid = max_sid + 1
    generated: list[dict] = []

    def gen_one(word: str) -> list[dict]:
        level = level_by_word.get(word, "N3")
        out = []
        for _ in range(3):
            try:
                ja = call_chat(
                    GEN_SYS,
                    GEN_INSTR.format(word=word, level=level),
                    temperature=0.8,
                )
            except Exception:
                continue
            # Algorithmic gates: ja language, length, sentence end, and
            # the target word actually present (dictionary form or its
            # stem for conjugated usages) — an example the learner cannot
            # locate the word in is unanswerable.
            start, end = word_offsets(ja, word)
            ok = (
                ja
                and len(ja) <= 60
                and ja.endswith(SENT_END)
                and detect_language(ja) == "ja"
                and start >= 0
            )
            if not ok:
                continue
            row = {
                "i": 0,
                "x": ja,
                "en": "",
                "ru": "",
                "vi": "",
                "ko": "",
                "f": [],
                "w": word,
            }
            for lang in LOCALES:
                try:
                    row[lang] = translate_one(ja, lang)
                except Exception:
                    row[lang] = ""
            if not all(row[lang] for lang in LOCALES):
                continue
            out.append(row)
        return out

    with ThreadPoolExecutor(8) as ex:
        for rows in ex.map(gen_one, holes):
            if not rows:
                continue
            word = rows[0]["w"]
            refs = []
            for row in rows:
                row["i"] = next_sid
                # offsets live in the index refs only; the row itself
                # keeps the furigana list ("f") untouched.
                start, end = word_offsets(row["x"], word)
                refs.append([next_sid, start, end])
                generated.append(row)
                next_sid += 1
            words[word] = {"refs": refs}

    all_rows = []
    for part in rows_by_file.values():
        all_rows.extend(part)
    all_rows.extend(generated)
    index["words"] = dict(sorted(words.items()))
    write_corpus(DATA, INDEX, all_rows, index)
    filled = sum(1 for w in holes if words.get(w, {}).get("refs"))
    print(f"generated sentences: {len(generated)} (words filled: {filled})", flush=True)
    print(f"total sentences now: {len(all_rows)}", flush=True)
    if holes and not generated:
        # Per-word LLM failures are swallowed above by design; a run that
        # covered nothing must not report success — the corpus was
        # rewritten byte-identical, so exit 0 would be a false green.
        print(
            f"error: {len(holes)} uncovered words, 0 sentences generated "
            "(LLM/translator unavailable?)",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
