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

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _translate_examples_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    RE_HANGUL,
    RE_CYR,
    RE_KANA,
    RE_CJK,
    RE_LATIN,
    RE_VI_MARK,
    detect_language,
    Heads,
)
from _translate_examples_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    TR_URL,
    SYS_EN,
    SYS_JA,
    INSTR_EN,
    INSTR_JA,
    LNAME,
    gen_one,
)
from _translate_examples_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    EMB_URL,
    embed,
)




REPO = Path(__file__).resolve().parent.parent
DATA = corpus_dir() / "examples" / "data"
WORK = Path("/tmp/opencode/examples_tr")
HEADS = Path("/home/yurvon/origa-translator/model/judge_heads_v3.pt")
LOCALES = ("ru", "vi", "ko")
BLOCK = 48
CONC = 15












def main() -> int:
    WORK.mkdir(parents=True, exist_ok=True)
    files = sorted(DATA.glob("s*.json"))
    rows: list[dict] = []
    for f in files:
        rows += json.loads(f.read_text(encoding="utf-8"))
    print(f"sentences: {len(rows)}", flush=True)

    done_f = WORK / "translations.jsonl"
    done: dict[tuple[int, str], dict] = {}
    if done_f.exists():
        for line in done_f.read_text(encoding="utf-8").splitlines():
            if line.strip():
                d = json.loads(line)
                done[(d["i"], d["lang"])] = d
    print(f"resume: {len(done)} translations already present", flush=True)

    judge_ok = False
    judge_retry_at = 0
    JUDGE_RETRY_BLOCKS = 20  # probe the embeddings server every N blocks
    heads = None
    try:
        ck = torch.load(HEADS, map_location="cpu")
        heads = Heads(ck["dim"])
        heads.load_state_dict(ck["heads"])
        heads.eval()
        judge_ok = True
        print("judge v3 heads loaded", flush=True)
    except Exception as e:  # judge is optional: embeddings server may be down
        print(f"judge unavailable ({e}); running generation-only", flush=True)

    pending = [(r, L) for r in rows for L in LOCALES if (r["i"], L) not in done]
    print(f"to translate: {len(pending)}", flush=True)
    t0 = time.perf_counter()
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
    by_file: dict[Path, list[dict]] = {
        f: json.loads(f.read_text(encoding="utf-8")) for f in files
    }
    for f, part in by_file.items():
        changed = False
        for r in part:
            for L in LOCALES:
                rec = done.get((r["i"], L))
                if rec and rec["gen"] and not rec["flags"]:
                    r[L] = rec["gen"]
                    changed = True
        if changed:
            f.write_text(
                json.dumps(part, ensure_ascii=False, separators=(",", ":")),
                encoding="utf-8",
            )
    filled = sum(
        1 for part in by_file.values() for r in part if all(r.get(L) for L in LOCALES)
    )
    print(
        f"merged; sentences with all 3 translations: {filled}/{len(rows)}", flush=True
    )
    print(
        f"stats: retried={n_retry} langfail={n_langfail} flagged={n_flag}", flush=True
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
