import json, time, urllib.request, urllib.parse

def get(url):
    req = urllib.request.Request(url, headers={'User-Agent':'Mozilla/5.0 (origa-research)'})
    return json.loads(urllib.request.urlopen(req, timeout=15).read().decode('utf-8'))

seeds = ["일본어", "일본어 공부", "jlpt", "한자 공부", "일본어 어플", "일본어 독학"]
for s in seeds:
    url = "https://ac.search.naver.com/nx/ac?st=1&r_lt=1&q=" + urllib.parse.quote(s)
    try:
        items = get(url).get("items", [[]])[0]
        print(f"[{s}] " + " · ".join(it[0] for it in items))
    except Exception as e:
        print(f"[{s}] ERR {type(e).__name__}")
    time.sleep(0.5)

print()
print("=== Wikipedia ko, monthly (2025-10 .. 2026-09, полные месяцы) ===")
for a in ["일본어능력시험", "일본어", "히라가나", "가타카나"]:
    try:
        u = f"https://wikimedia.org/api/rest_v1/metrics/pageviews/per-article/ko.wikipedia/all-access/user/{urllib.parse.quote(a)}/monthly/2025101000/2026093000"
        d = get(u)
        views = [x['views'] for x in d['items']]
        print(f"{a}: mean {sum(views)//len(views)}/mo; first {views[0]}, peak {max(views)}, last {views[-1]}")
    except Exception as e:
        print(f"{a}: ERR {type(e).__name__}")
    time.sleep(0.4)
