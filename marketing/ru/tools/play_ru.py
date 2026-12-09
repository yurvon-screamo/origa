import json, re, time, urllib.parse, urllib.request

SEEDS = ["в каком приложении лучше учить японский", "учить японский с нуля",
         "учить японский бесплатно", "учить японский по аниме",
         "можно ли учить японский в дуолинго", "японский язык",
         "изучение японского", "кандзи", "хирагана", "jlpt"]

UA = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/153 Safari/537.36"}

def card(text, start):
    seg = text[start:start+3000]
    m = re.search(r'<span[^>]*>([^<]{3,80})</span>', seg)
    title = m.group(1) if m else None
    r = re.search(r'aria-label="Средняя оценка: ([\d,]+) из 5"', seg)
    rating = r.group(1) if r else None
    return title, rating

def search(q, gl="RU", hl="ru"):
    url = ("https://play.google.com/store/search?q=" + urllib.parse.quote(q) +
           f"&c=apps&hl={hl}&gl={gl}")
    req = urllib.request.Request(url, headers=UA)
    with urllib.request.urlopen(req, timeout=20) as r:
        text = r.read().decode("utf-8", "replace")
    out, seen = [], set()
    for m in re.finditer(r'href="/store/apps/details\?id=(com\.[a-zA-Z0-9_.]+)"', text):
        pid = m.group(1)
        if pid in seen: continue
        seen.add(pid)
        title, rating = card(text, m.start())
        if title:
            out.append({"pos": len(out)+1, "id": pid, "title": title, "rating": rating})
        if len(out) >= 20: break
    return out

slice_ = {}
for q in SEEDS:
    res = search(q)
    slice_[q] = res
    print(f"── {q} ({len(res)})")
    for it in res[:5]:
        print(f"  {it['pos']:2d}. {it['title'][:38]:40s} [{it['rating'] or '-'}]")
    time.sleep(1.5)

json.dump(slice_, open("play_ru_slice_2026-10-12.json", "w"), ensure_ascii=False, indent=1)
