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
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _generate_missing_examples_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    atomic_write,  # noqa: F401
    word_offsets,  # noqa: F401
    RE_HANGUL,  # noqa: F401
    RE_CYR,  # noqa: F401
    RE_KANA,  # noqa: F401
    RE_CJK,  # noqa: F401
    RE_LATIN,  # noqa: F401
    RE_VI_MARK,  # noqa: F401
    detect_language,  # noqa: F401
)
from _generate_missing_examples_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    write_corpus,  # noqa: F401
)
from _generate_missing_examples_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    TR_URL,  # noqa: F401
    call_chat,  # noqa: F401
    translate_one,  # noqa: F401
)


REPO = Path(__file__).resolve().parent.parent
DATA = corpus_dir() / "examples" / "data"
INDEX = corpus_dir() / "examples" / "index.json"
LOCALES = ("ru", "vi", "ko")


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

SENT_END = ("。", "？", "！")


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
