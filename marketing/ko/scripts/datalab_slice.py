#!/usr/bin/env python3
"""NAVER DataLab API: monthly trend slice for KO seeds.
Partner keys (until 2027-06-30 fade-out) — migrate to own NCP pair later.
Usage: python3 datalab_slice.py [start=YYYY-MM-DD] [end=YYYY-MM-DD] [out.json]"""
import json, os, sys, urllib.request
from datetime import datetime, timezone

CID = os.environ.get("NAVER_DATALAB_CLIENT_ID", "")
SECRET = os.environ.get("NAVER_DATALAB_CLIENT_SECRET", "")
GROUPS = [
    {"groupName": "일본어 공부", "keywords": ["일본어 공부", "일본어 공부법", "일본어 공부 순서"]},
    {"groupName": "jlpt", "keywords": ["jlpt", "jlpt 접수", "jlpt 일정"]},
    {"groupName": "한자 공부", "keywords": ["한자 공부", "일본어 한자"]},
    {"groupName": "일본어 어플", "keywords": ["일본어 어플", "일본어 앱", "일본어 배우기 어플"]},
]

if not CID or not SECRET:
    sys.exit("Set NAVER_DATALAB_CLIENT_ID / NAVER_DATALAB_CLIENT_SECRET in .env")

start = sys.argv[1] if len(sys.argv) > 1 else "2025-10-01"
end = sys.argv[2] if len(sys.argv) > 2 else "2026-10-01"
body = json.dumps({"startDate": start, "endDate": end, "timeUnit": "month", "keywordGroups": GROUPS}).encode()
req = urllib.request.Request("https://openapi.naver.com/v1/datalab/search", data=body, method="POST", headers={
    "X-Naver-Client-Id": CID, "X-Naver-Client-Secret": SECRET, "Content-Type": "application/json"})
r = urllib.request.urlopen(req, timeout=25)
d = json.loads(r.read().decode())

for res in d["results"]:
    data = res["data"]
    avg = sum(pt["ratio"] for pt in data) / len(data)
    peak = max(data, key=lambda pt: pt["ratio"])
    print(f"[{res['title']}] avg {avg:.1f}, peak {peak['ratio']:.0f} @ {peak['period'][:7]}")

out_path = sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "datalab_ko_raw.json")
json.dump({"generated": datetime.now(timezone.utc).isoformat(), "results": d},
          open(out_path, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print(f"saved {out_path}")
