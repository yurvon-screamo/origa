#!/usr/bin/env python3
"""Naver Search Ad API: keywordstool — absolute monthly PC/Mobile search volumes.
Auth: HMAC-SHA256(timestamp+method+uri, secret). Usage: python3 searchad_keywords.py <out.json>"""
import base64, hashlib, hmac, json, os, sys, time, urllib.parse, urllib.request
from datetime import datetime, timezone

API_KEY = os.environ.get("NAVER_SEARCHAD_API_KEY", "")
SECRET  = os.environ.get("NAVER_SEARCHAD_SECRET", "")
CUSTOMER= os.environ.get("NAVER_SEARCHAD_CUSTOMER", "")
BASE    = "https://api.searchad.naver.com"

if not API_KEY or not SECRET or not CUSTOMER:
    sys.exit("Set NAVER_SEARCHAD_API_KEY / NAVER_SEARCHAD_SECRET / NAVER_SEARCHAD_CUSTOMER in .env")

def signed_get(uri_path, params):
    ts = str(int(datetime.now(timezone.utc).timestamp() * 1000))
    qs = urllib.parse.urlencode(params)
    sig = base64.b64encode(hmac.new(SECRET.encode(), f"{ts}.GET.{uri_path}?{qs}".encode(), hashlib.sha256).digest()).decode()
    req = urllib.request.Request(f"{BASE}{uri_path}?{qs}", headers={
        "X-Timestamp": ts, "X-API-KEY": API_KEY, "X-Customer": CUSTOMER,
        "X-Signature": sig, "Content-Type": "application/json; charset=UTF-8"})
    try:
        r = urllib.request.urlopen(req, timeout=20)
        return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "ignore")[:300]
    except Exception as e:
        return None, f"{type(e).__name__}: {str(e)[:120]}"

SEEDS = ["일본어 공부","일본어 어플","jlpt","한자 공부","일본어 독학","일본어 배우기","히라가나","일본어 능력시험","일본어 한자"]
out, errors = {}, []
for i in range(0, len(SEEDS), 5):
    batch = SEEDS[i:i+5]
    st, body = signed_get("/keywordstool", {"hintKeywords": ",".join(batch), "showDetail": "1"})
    if st == 200 and isinstance(body, list):
        for row in body:
            rk = row.get("relKeyword","")
            out[rk] = {"pc": row.get("monthlyPcQcCnt"), "mobile": row.get("monthlyMobileQcCnt"),
                       "compIdx": row.get("compIdx"), "seeds": batch}
        print(f"batch {batch}: OK, {len(body)} rows")
    else:
        errors.append({"batch": batch, "status": st, "body": body})
        print(f"batch {batch}: {st} | {str(body)[:150]}")
    time.sleep(1.0)

out_path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "searchad_ko_raw.json")
json.dump({"generated": datetime.now(timezone.utc).isoformat(), "keywords": out, "errors": errors},
          open(out_path, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
rows = [(k, v["pc"], v["mobile"]) for k, v in out.items()
        if isinstance(v["pc"], int) or isinstance(v["mobile"], int)]
rows.sort(key=lambda x: -((x[1] or 0) + (x[2] or 0)))
print("\n=== TOP-25 by total monthly volume (PC+Mobile) ===")
for k, pc, mb in rows[:25]:
    print(f"{k}: PC {pc} / Mobile {mb}")
print(f"\nsaved {out_path}; rows={len(out)}; errors={len(errors)}")
