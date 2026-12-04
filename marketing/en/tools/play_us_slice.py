#!/usr/bin/env python3
"""Google Play US storefront search slice — keyless HTML parse."""
import re
import time
import urllib.parse
import urllib.request

UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36"
SEEDS = ["learn japanese", "jlpt", "japanese flashcards", "kanji", "japanese ocr",
         "hiragana", "learn japanese offline", "anki alternative", "japanese reading",
         "study japanese", "japanese dictionary"]
GL, HL = "US", "en"


def fetch(term):
    url = "https://play.google.com/store/search?" + urllib.parse.urlencode(
        {"q": term, "c": "apps", "gl": GL, "hl": HL})
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", "ignore")


def parse(html):
    apps = []
    for b in re.split(r'<a class="Si6A0c', html)[1:]:
        m = re.search(r'href="/store/apps/details\?id=([\w.]+)"', b)
        if not m:
            continue
        spans = re.findall(r'<span[^>]*>([^<]{2,80})</span>', b[:3000])
        rating = next((s for s in spans if re.match(r'^\d\.\d$', s)), "")
        apps.append({"id": m.group(1), "title": spans[0] if spans else "",
                     "dev": spans[1] if len(spans) > 1 else "", "rating": rating})
    seen, out = set(), []
    for a in apps:
        if a["id"] in seen:
            continue
        seen.add(a["id"])
        out.append(a)
    return out


if __name__ == "__main__":
    for term in SEEDS:
        try:
            res = parse(fetch(term))
        except Exception as e:
            print(f"## {term}: ERR {e}")
            continue
        print(f"\n## {term}  ({len(res)} apps)")
        for i, a in enumerate(res[:10], 1):
            print(f"  {i:>2}. {a['title'][:38]:38} {a['rating']:4} [{a['id'][:28]}] {a['dev'][:20]}")
        time.sleep(4)
