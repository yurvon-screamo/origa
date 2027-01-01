#!/usr/bin/env python3
"""Translate cdn/examples/data/*.json sentences into ru/vi/ko via origa-translator.

en comes from the Tanaka corpus (already in the data). For ru/vi/ko:
  1. greedy generation via vLLM :8091 (tr600k LoRA), EN instruction,
     language-routing check, JA-instruction retry (prod recipe)
  2. algorithmic flags: empty / equals ja / latin-script impurities
  3. judge v3 score (query=ja, passage=cand vs passage=en) — recorded,
     NOT used to reject: absolute scores are not calibrated across locales.

Checkpointed per block with auto-resume (progress in /tmp/opencode/examples_tr/).
Merged output is written back into cdn/examples/data/s*.json.
"""

from __future__ import annotations

import json
import re
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import requests
import torch
import torch.nn.functional as F
from _cdn_corpus import corpus_dir
import sys as _sys_3493
from pathlib import Path as _Path_3493
from _translate_examples_main_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_0,  # noqa: F401
    WORK,  # noqa: F401
    DATA,  # noqa: F401
)
from _translate_examples_main_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_10,  # noqa: F401
    LOCALES,  # noqa: F401
)
from _translate_examples_main_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_1,  # noqa: F401
    HEADS,  # noqa: F401
)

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
from _translate_examples_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    TR_URL,  # noqa: F401
    SYS_EN,  # noqa: F401
    SYS_JA,  # noqa: F401
    INSTR_EN,  # noqa: F401
    INSTR_JA,  # noqa: F401
    LNAME,  # noqa: F401
    gen_one,  # noqa: F401
)
from _translate_examples_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    EMB_URL,  # noqa: F401
    embed,  # noqa: F401
)


REPO = Path(__file__).resolve().parent.parent
BLOCK = 48
CONC = 15


def main() -> int:
    (done, done_f, f, files, judge_ok, judge_retry_at, rows) = _main_part_0()
    (JUDGE_RETRY_BLOCKS, L, ck, heads, judge_ok, pending, r, t0) = _main_part_1(
        done, rows
    )
    n_done = n_retry = n_langfail = n_flag = 0

    out_f = open(done_f, "a", encoding="utf-8")
    try:
        for start in range(0, len(pending), BLOCK):
            block = pending[start : start + BLOCK]
            with ThreadPoolExecutor(CONC) as ex:
                gens = list(ex.map(lambda j: gen_one(j[0]["x"], j[1]), block))

            scores: dict[tuple[int, str], tuple[float, float]] = {}
            if judge_ok:
                try:
                    queries = list(dict.fromkeys(j[0]["x"] for j in block))
                    passages = list(
                        dict.fromkeys(
                            [g for g, _, _ in gens] + [j[0]["en"] for j in block]
                        )
                    )
                    Vq = embed(queries, "query: ")
                    Vp = embed(passages, "passage: ")
                    with torch.no_grad():
                        for (r, L), (gen, _, _) in zip(block, gens):
                            q = torch.from_numpy(Vq[r["x"]]).unsqueeze(0)
                            cands = torch.stack(
                                [
                                    torch.from_numpy(Vp[gen]),
                                    torch.from_numpy(Vp[r["en"]]),
                                ]
                            )
                            sc = heads(q, cands)
                            scores[(r["i"], L)] = (float(sc[0]), float(sc[1]))
                except (requests.RequestException, RuntimeError) as e:
                    print(
                        f"judge unavailable ({e.__class__.__name__}); "
                        "continuing generation-only, will retry later",
                        flush=True,
                    )
                    judge_ok = False
                    judge_retry_at = n_done + JUDGE_RETRY_BLOCKS * BLOCK
            elif not judge_ok and n_done >= judge_retry_at:
                # embeddings server may have come up mid-run
                try:
                    embed(["テスト"], "query: ")
                    ck = torch.load(HEADS, map_location="cpu")
                    heads = Heads(ck["dim"])
                    heads.load_state_dict(ck["heads"])
                    heads.eval()
                    judge_ok = True
                    print("judge reconnected", flush=True)
                except Exception:
                    judge_retry_at = n_done + JUDGE_RETRY_BLOCKS * BLOCK

            for (r, L), (gen, lang_ok, retries) in zip(block, gens):
                flags = []
                if not gen:
                    flags.append("empty")
                if gen.strip() == r["x"].strip():
                    flags.append("equals_ja")
                det = detect_language(gen)
                if det != L:
                    flags.append(f"lang:{det}")
                if L in ("ru", "ko"):
                    # Vietnamese IS latin script; for ru/ko flag heavy latin
                    # admixtures (names/brands below the threshold are fine).
                    latin_words = len(re.findall(r"[A-Za-z]{2,}", gen))
                    if latin_words >= 3:
                        flags.append("latin_mix")
                m = scores.get((r["i"], L))
                rec = {
                    "i": r["i"],
                    "lang": L,
                    "gen": gen,
                    "lang_ok": lang_ok,
                    "retries": retries,
                    "flags": flags,
                    "score_gen": round(m[0], 4) if m else None,
                    "score_en": round(m[1], 4) if m else None,
                }
                done[(r["i"], L)] = rec
                out_f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                n_done += 1
                n_retry += retries
                if not lang_ok:
                    n_langfail += 1
                if flags:
                    n_flag += 1
            out_f.flush()
            n_gen = len(done)
            if n_gen % 480 < BLOCK:
                el = time.perf_counter() - t0
                print(
                    f"progress {n_gen}/{len(pending) + len(done)} "
                    f"({n_gen * 1.0 / max(el, 1):.1f}/s, "
                    f"langfail={n_langfail}, flagged={n_flag})",
                    flush=True,
                )
    finally:
        out_f.close()

    # merge into data files
    (L, r, rec) = _main_part_10(L, done, f, files, r, rec, rows)
    print(
        f"stats: retried={n_retry} langfail={n_langfail} flagged={n_flag}", flush=True
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
