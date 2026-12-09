import json, re, time, urllib.parse, urllib.request

UA = {'User-Agent': 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/153.0 Safari/537.36',
      'Accept-Language': 'ko-KR,ko;q=0.9'}

def search_play(q, gl='KR', hl='ko', n=40):
    url = f"https://play.google.com/store/search?q={urllib.parse.quote(q)}&c=apps&gl={gl}&hl={hl}"
    req = urllib.request.Request(url, headers=UA)
    html = urllib.request.urlopen(req, timeout=20).read().decode('utf-8', 'ignore')
    # пакеты и имена из embedded данных: /store/apps/details?id=<pkg> рядом с именами
    pairs = re.findall(r'/store/apps/details\?id=([a-zA-Z0-9._]+)"[^>]*>(?:<[^>]+>)*([^<]{2,80})<', html)
    # альтернативный паттерн: имя до ссылки в тексте
    items, seen = [], set()
    for pkg, name in pairs:
        name = name.strip()
        if pkg not in seen and name and not name.startswith(('http','Перейти','이동')):
            seen.add(pkg); items.append((pkg, name))
        if len(items) >= n: break
    return items

seeds = ["일본어 공부 어플","일본어 공부","일본어 어플","jlpt","한자 공부","일본어 독학","일본어 배우기","히라가나"]
out = {}
for s in seeds:
    items = search_play(s)
    out[s] = items
    has = next((i+1 for i,(p,_) in enumerate(items) if p=='net.uwuwu.origa'), None)
    print(f"[{s}] parsed={len(items)} origa_pos={has}")
    print("   top10:", " | ".join(n[:34] for _, n in items[:10]))
    time.sleep(1.5)
import sys, os
out_path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), 'play_kr_slice_raw.json')
json.dump(out, open(out_path, 'w'), ensure_ascii=False, indent=1)
print(f"saved {out_path}")
