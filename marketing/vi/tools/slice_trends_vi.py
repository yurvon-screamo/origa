#!/usr/bin/env python
"""VI market — Google Trends slice via pytrends.
Seeds from §15 of docs/marketing/research/2026-09-16-keyword-research.md + VI blog target_keywords.
Usage: ./venv/bin/python slice_trends_vi.py > out.json (or redirect .md table)
"""
import json
import time

from pytrends.request import TrendReq

OUT = {}

pt = TrendReq(hl="vi-VN", geo="VN", timeout=(10, 30), retries=2, backoff_factor=1.5)

SEEDS = [
    ["học tiếng nhật"],
    ["hán tự"],
    ["tiếng nhật"],
    ["jlpt"],
    ["app học tiếng nhật"],
    ["tiếng nhật cho người mới"],
]

# 1) interest_over_time per seed (12 months, weekly)
for seed in SEEDS:
    try:
        pt.build_payload(seed, timeframe="today 12-m")
        df = pt.interest_over_time()
        if df is None or df.empty:
            OUT[seed[0]] = {"avg": 0.0, "last4": 0.0, "n_weeks": 0}
            continue
        col = seed[0]
        series = df[col] if col in df else df[df.columns[0]]
        series = series.dropna()
        avg = float(series.mean())
        last4 = float(series.tail(4).mean())
        OUT[seed[0]] = {
            "avg_12m": round(avg, 1),
            "avg_last_4w": round(last4, 1),
            "n_weeks": int(len(series)),
        }
        time.sleep(3)
    except Exception as e:  # noqa: BLE001
        OUT[seed[0]] = {"error": str(e)[:200]}
        time.sleep(8)

# 2) related queries for the two core seeds
RELATED = {}
for seed in ["học tiếng nhật", "hán tự"]:
    try:
        pt.build_payload([seed], timeframe="today 12-m")
        rq = pt.related_queries()
        entry = {}
        for kind in ("top", "rising"):
            df = rq.get(seed, {}).get(kind)
            if df is not None and not df.empty:
                entry[kind] = [
                    {"q": r["query"], "v": r["value"]}
                    for r in df.head(10).to_dict("records")
                ]
        RELATED[seed] = entry
        time.sleep(3)
    except Exception as e:  # noqa: BLE001
        RELATED[seed] = {"error": str(e)[:200]}

print(json.dumps({"interest": OUT, "related": RELATED}, ensure_ascii=False, indent=1))
