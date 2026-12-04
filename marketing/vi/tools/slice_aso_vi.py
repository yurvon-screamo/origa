#!/usr/bin/env python
"""App Store (VI storefront) slice — iTunes Search API, keyless.
Seeds: from VI trends slice + §15 (app-intent lives in stores, not web).
Usage: ./venv/bin/python slice_aso_vi.py
"""
import json
import time
import urllib.parse
import urllib.request

CC = "vn"  # storefront
SEEDS = [
    "học tiếng nhật",
    "app học tiếng nhật",
    "học tiếng nhật miễn phí",
    "học tiếng nhật cho người mới",
    "hán tự",
    "jlpt",
    "học kanji",
    "tiếng nhật giao tiếp",
    "learn japanese",
    "origa",
]


def itunes_search(term, cc=CC, limit=50):
    url = (
        "https://itunes.apple.com/search?"
        + urllib.parse.urlencode(
            {"term": term, "country": cc, "entity": "software", "limit": limit}
        )
    )
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.loads(r.read().decode())


def suggestions(term, cc=CC):
    """Undocumented Apple search-suggestions endpoint; may 403 without store headers."""
    url = (
        "https://itunes.apple.com/WebObjects/MZStore.woa/wa/searchSuggestions?"
        + urllib.parse.urlencode({"term": term, "country": cc})
    )
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": "AppStore/2.0 iOS/17.0 model/iPhone14,2",
            "Accept": "application/json",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return json.loads(r.read().decode())
    except Exception as e:  # noqa: BLE001
        return {"error": str(e)[:160]}


out = {}
for term in SEEDS:
    try:
        d = itunes_search(term)
        results = d.get("results", [])
        apps = []
        for i, a in enumerate(results, 1):
            apps.append(
                {
                    "rank": i,
                    "track": a.get("trackName"),
                    "id": a.get("trackId"),
                    "dev": a.get("artistName"),
                    "rating": a.get("averageUserRating"),
                    "n_rating": a.get("userRatingCount"),
                }
            )
        origa = [a for a in apps if "origa" in (a["track"] or "").lower()]
        out[term] = {
            "result_count": d.get("resultCount"),
            "origa": origa,
            "top5": apps[:5],
        }
        time.sleep(2)
    except Exception as e:  # noqa: BLE001
        out[term] = {"error": str(e)[:160]}
        time.sleep(5)

sug = {}
for term in ["học tiếng nhật", "hán tự", "jlpt"]:
    sug[term] = suggestions(term)
    time.sleep(2)

print(json.dumps({"search": out, "suggestions": sug}, ensure_ascii=False, indent=1))
