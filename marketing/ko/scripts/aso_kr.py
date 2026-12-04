import json, time, urllib.request, urllib.parse

def itunes(params):
    url = "https://itunes.apple.com/search?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={'User-Agent':'Mozilla/5.0'})
    return json.loads(urllib.request.urlopen(req, timeout=20).read())

seeds = ["일본어 공부 어플","일본어 공부","일본어 어플","jlpt","jlpt 공부","한자 공부","일본어 독학","일본어 배우기","히라가나","일본어 능력시험"]
res = {}
for s in seeds:
    try:
        d = itunes({"term": s, "country": "kr", "lang": "ko_kr", "entity": "software", "limit": 100})
        apps = d.get('results', [])
        pos = next((i+1 for i,r in enumerate(apps) if r.get('bundleId')=='net.uwuwu.origa'), None)
        top5 = [r['trackName'] for r in apps[:5]]
        genres = {}
        for r in apps:
            g = r.get('primaryGenreName','?'); genres[g] = genres.get(g,0)+1
        res[s] = {"count": len(apps), "origa_pos": pos, "top5": top5, "genres_top": sorted(genres.items(), key=lambda x:-x[1])[:4]}
        print(f"{s}: n={len(apps)}, Origa pos={pos}")
        print("   top5:", " | ".join(top5))
        print("   genres:", genres_top if False else res[s]['genres_top'])
    except Exception as e:
        print(f"{s}: ERR {type(e).__name__} {e}")
    time.sleep(1.2)

json.dump(res, open('/tmp/opencode/aso_kr_slice.json','w'), ensure_ascii=False, indent=1)
print("saved /tmp/opencode/aso_kr_slice.json")
