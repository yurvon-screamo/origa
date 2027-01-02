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

Language checks live in translation_language_check, the translator and
embeddings clients in translation_model_clients; this entry owns the
corpus IO, the judge lifecycle and the block loop.
"""

from __future__ import annotations

import json
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests
import torch
import torch.nn.functional as F
from _cdn_corpus import corpus_dir
from translation_language_check import translation_flags
from translation_model_clients import embed, gen_one

DATA = corpus_dir() / "examples" / "data"
WORK = Path("/tmp/opencode/examples_tr")
HEADS = Path("/home/yurvon/origa-translator/model/judge_heads_v3.pt")
LOCALES = ("ru", "vi", "ko")
BLOCK = 48
CONC = 15
# Probe the embeddings server again after this many blocks of failure.
JUDGE_RETRY_BLOCKS = 20

# One pending unit of work: a corpus row and a target locale.
Job = tuple[dict, str]
# One generation result: (text, lang_ok, retries) from gen_one.
GenResult = tuple[str, bool, int]


class Heads(torch.nn.Module):
    """Judge v3 heads: query (ja state) x passage (translation) cosine."""

    def __init__(self, dim):
        super().__init__()
        self.s = torch.nn.Sequential(
            torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256)
        )
        self.a = torch.nn.Sequential(
            torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256)
        )

    def forward(self, sv, av):
        zq = F.normalize(self.s(sv), dim=-1)
        zc = F.normalize(self.a(av), dim=-1)
        return (zq * zc).sum(-1)


def load_heads() -> Heads:
    ck = torch.load(HEADS, map_location="cpu")
    heads = Heads(ck["dim"])
    heads.load_state_dict(ck["heads"])
    heads.eval()
    return heads


class JudgeState:
    """Judge availability across blocks: load once, fail soft, re-probe.

    The judge only records scores, so an embeddings outage degrades the
    run to generation-only instead of stopping it; every
    JUDGE_RETRY_BLOCKS blocks the server is probed again.
    """

    def __init__(self) -> None:
        self.heads: Heads | None = None
        self.ok = False
        self.retry_at = 0
        try:
            self.heads = load_heads()
            self.ok = True
            print("judge v3 heads loaded", flush=True)
        except Exception as e:  # judge is optional: embeddings server may be down
            print(f"judge unavailable ({e}); running generation-only", flush=True)

    def _degrade(self, done_count: int) -> None:
        self.ok = False
        self.retry_at = done_count + JUDGE_RETRY_BLOCKS * BLOCK

    def score_block(
        self, block: list[Job], gens: list[GenResult], done_count: int
    ) -> dict[tuple[int, str], tuple[float, float]]:
        """Judge scores for one block; {} when the judge is unavailable."""
        if not self.ok:
            self._maybe_reconnect(done_count)
            return {}
        try:
            return self._score(block, gens)
        except (requests.RequestException, RuntimeError) as e:
            print(
                f"judge unavailable ({e.__class__.__name__}); "
                "continuing generation-only, will retry later",
                flush=True,
            )
            self._degrade(done_count)
            return {}

    def _score(
        self, block: list[Job], gens: list[GenResult]
    ) -> dict[tuple[int, str], tuple[float, float]]:
        queries = list(dict.fromkeys(j[0]["x"] for j in block))
        passages = list(
            dict.fromkeys([g for g, _, _ in gens] + [j[0]["en"] for j in block])
        )
        vq = embed(queries, "query: ")
        vp = embed(passages, "passage: ")
        scores: dict[tuple[int, str], tuple[float, float]] = {}
        with torch.no_grad():
            for (r, lang), (gen, _, _) in zip(block, gens):
                q = torch.from_numpy(vq[r["x"]]).unsqueeze(0)
                cands = torch.stack(
                    [
                        torch.from_numpy(vp[gen]),
                        torch.from_numpy(vp[r["en"]]),
                    ]
                )
                sc = self.heads(q, cands)
                scores[(r["i"], lang)] = (float(sc[0]), float(sc[1]))
        return scores

    def _maybe_reconnect(self, done_count: int) -> None:
        if done_count < self.retry_at:
            return
        # embeddings server may have come up mid-run
        try:
            embed(["テスト"], "query: ")
            self.heads = load_heads()
            self.ok = True
            print("judge reconnected", flush=True)
        except Exception:
            self._degrade(done_count)


def load_rows(files: list[Path]) -> list[dict]:
    rows: list[dict] = []
    for f in files:
        rows += json.loads(f.read_text(encoding="utf-8"))
    return rows


def load_done(done_f: Path) -> dict[tuple[int, str], dict]:
    done: dict[tuple[int, str], dict] = {}
    if done_f.exists():
        for line in done_f.read_text(encoding="utf-8").splitlines():
            if line.strip():
                d = json.loads(line)
                done[(d["i"], d["lang"])] = d
    return done


def generate_block(block: list[Job]) -> list[GenResult]:
    with ThreadPoolExecutor(CONC) as ex:
        return list(ex.map(lambda j: gen_one(j[0]["x"], j[1]), block))


def build_record(
    row: dict, lang: str, gen_result: GenResult, scores: dict
) -> tuple[dict, list[str]]:
    """One checkpoint record and its flags, from one (row, locale, gen)."""
    gen, lang_ok, retries = gen_result
    flags = translation_flags(gen, row["x"], lang)
    m = scores.get((row["i"], lang))
    rec = {
        "i": row["i"],
        "lang": lang,
        "gen": gen,
        "lang_ok": lang_ok,
        "retries": retries,
        "flags": flags,
        "score_gen": round(m[0], 4) if m else None,
        "score_en": round(m[1], 4) if m else None,
    }
    return rec, flags


def merge_into_files(files: list[Path], done: dict[tuple[int, str], dict]) -> int:
    """Write accepted translations back; returns fully translated count."""
    by_file: dict[Path, list[dict]] = {
        f: json.loads(f.read_text(encoding="utf-8")) for f in files
    }
    for f, part in by_file.items():
        changed = False
        for r in part:
            for lang in LOCALES:
                rec = done.get((r["i"], lang))
                if rec and rec["gen"] and not rec["flags"]:
                    r[lang] = rec["gen"]
                    changed = True
        if changed:
            f.write_text(
                json.dumps(part, ensure_ascii=False, separators=(",", ":")),
                encoding="utf-8",
            )
    return sum(
        1 for part in by_file.values() for r in part if all(r.get(L) for L in LOCALES)
    )


def report_progress(
    done_count: int, total: int, t0: float, langfail: int, flagged: int
) -> None:
    if done_count % 480 >= BLOCK:
        return
    el = time.perf_counter() - t0
    print(
        f"progress {done_count}/{total} "
        f"({done_count * 1.0 / max(el, 1):.1f}/s, "
        f"langfail={langfail}, flagged={flagged})",
        flush=True,
    )


def main() -> int:
    WORK.mkdir(parents=True, exist_ok=True)
    files = sorted(DATA.glob("s*.json"))
    rows = load_rows(files)
    print(f"sentences: {len(rows)}", flush=True)

    done_f = WORK / "translations.jsonl"
    done = load_done(done_f)
    print(f"resume: {len(done)} translations already present", flush=True)

    judge = JudgeState()
    pending: list[Job] = [
        (r, L) for r in rows for L in LOCALES if (r["i"], L) not in done
    ]
    print(f"to translate: {len(pending)}", flush=True)
    t0 = time.perf_counter()
    n_done = n_retry = n_langfail = n_flag = 0

    out_f = open(done_f, "a", encoding="utf-8")
    try:
        for start in range(0, len(pending), BLOCK):
            block = pending[start : start + BLOCK]
            gens = generate_block(block)
            scores = judge.score_block(block, gens, n_done)

            for (r, L), gen_result in zip(block, gens):
                rec, flags = build_record(r, L, gen_result, scores)
                done[(r["i"], L)] = rec
                out_f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                n_done += 1
                n_retry += gen_result[2]
                if not gen_result[1]:
                    n_langfail += 1
                if flags:
                    n_flag += 1
            out_f.flush()
            report_progress(len(done), len(pending) + len(done), t0, n_langfail, n_flag)
    finally:
        out_f.close()

    filled = merge_into_files(files, done)
    print(
        f"merged; sentences with all 3 translations: {filled}/{len(rows)}", flush=True
    )
    print(
        f"stats: retried={n_retry} langfail={n_langfail} flagged={n_flag}", flush=True
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
