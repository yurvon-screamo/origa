import time
from pytrends.request import TrendReq
pt = TrendReq(hl='ko', tz=0, timeout=(10,30), retries=2, backoff_factor=2)
for attempt in range(3):
    try:
        pt.build_payload(["일본어 공부", "jlpt", "일본어 배우기"], timeframe='today 12-m', geo='KR')
        df = pt.interest_over_time()
        if df is not None and not df.empty:
            df = df.drop(columns=[c for c in ['isPartial'] if c in df.columns])
            print("=== pytrends 12m mean ===")
            print(df.mean().sort_values(ascending=False).round(1).to_string())
            print("--- last 3m ---")
            print(df.tail(13).mean().sort_values(ascending=False).round(1).to_string())
        else:
            print("empty")
        break
    except Exception as e:
        print(f"attempt {attempt}: {type(e).__name__}"); time.sleep(60)
