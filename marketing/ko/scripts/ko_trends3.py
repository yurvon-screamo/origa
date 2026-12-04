import time
from pytrends.request import TrendReq
pt = TrendReq(hl='ko', tz=0, timeout=(10,30), retries=2, backoff_factor=2)
try:
    pt.build_payload(["jlpt", "일본어 능력시험"], timeframe='today 12-m', geo='KR')
    df = pt.interest_over_time().drop(columns=['isPartial'], errors='ignore')
    m = df.resample('ME').mean().round(1)
    print("=== JLPT monthly (KR) ===")
    print(m.to_string())
    time.sleep(20)
    pt.build_payload(["jlpt"], timeframe='KR', geo='KR')  # related via geo
    rq = pt.related_queries()
    for k, v in rq.items():
        if v.get('top') is not None:
            print(f"--- related top: {k}")
            print(v['top'].head(8).to_string(index=False))
        if v.get('rising') is not None:
            print(f"--- related rising: {k}")
            print(v['rising'].head(8).to_string(index=False))
except Exception as e:
    print(f"{type(e).__name__}: {e}")
