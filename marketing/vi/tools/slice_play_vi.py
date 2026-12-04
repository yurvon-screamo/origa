#!/usr/bin/env python
"""Google Play VN storefront slice — keyless HTML scrape of public search.
Seeds from VI trends slice + §15. NOTE: Origa is in closed testing on Play,
so public search cannot show it — this maps the field we will enter.
Usage: ./venv/bin/python slice_play_vi.py
"""
import html
import json
import re
import time
import urllib.parse
import urllib.request

UA = ("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/120.0 Safari/537.36")
BASE = "https://play.google.com/store/search?c=apps&gl=VN&hl=vi&q="

SEEDS = [
    "học tiếng nhật",
    "app học tiếng nhật",
    "học tiếng nhật miễn phí",
    "hán tự",
    "học kanji",
    "jlpt",
    "jlpt n5",
    "tiếng nhật giao tiếp",
    "learn japanese",
]


def fetch(term):
    url = BASE + urllib.parse.quote(term)
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept-Language": "vi-VN,vi"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", errors="ignore")


CARD = '<a class="Si6A0c'
PKG = re.compile(r'store/apps/details\?id=([a-zA-Z0-9._]+)')
SPAN = re.compile(r'<span[^>]*>([^<>]{2,120})</span>')


def parse(page):
    cards = []
    for chunk in page.split(CARD)[1:]:
        m = PKG.search(chunk[:600])
        if not m:
            continue
        pkg = m.group(1)
        spans = [html.unescape(t.strip()) for t in SPAN.findall(chunk[:2500])]
        title = spans[0] if spans else ""
        dev = spans[1] if len(spans) > 1 else ""
        rating = spans[2] if len(spans) > 2 else ""
        cards.append({"pkg": pkg, "title": title, "dev": dev, "rating": rating})
    # dedupe by pkg preserving order
    seen, out = set(), []
    for c in cards:
        if c["pkg"] in seen:
            continue
        seen.add(c["pkg"])
        out.append(c)
    return out


out = {}
for term in SEEDS:
    try:
        cards = parse(fetch(term))
        origa = [c for c in cards if "origa" in c["pkg"].lower() or "origa" in c["title"].lower()]
        out[term] = {
            "n_cards": len(cards),
            "origa": origa,
            "top10": [{"rank": i + 1, **c} for i, c in enumerate(cards[:10])],
        }
    except Exception as e:  # noqa: BLE001
        out[term] = {"error": str(e)[:160]}
    time.sleep(4)

print(json.dumps(out, ensure_ascii=False, indent=1))
