#!/usr/bin/env python3
"""App Store Connect metadata editor (subtitle/keywords per locale).
Env: ASC_KEY_ID, ASC_ISSUER_ID, ASC_PRIVATE_KEY_PATH (see marketing/.env)."""
import os, sys, time, json, urllib.request
import jwt

BASE = "https://api.appstoreconnect.apple.com"
KEY_ID = os.environ["ASC_KEY_ID"]
ISSUER = os.environ["ASC_ISSUER_ID"]
P8 = os.environ.get("ASC_PRIVATE_KEY_PATH", "keys/AuthKey_55LAT9GQ7U.p8")
BUNDLE = "net.uwuwu.origa"

def jwt_token():
    now = int(time.time())
    # aud is REQUIRED in practice for ASC JWTs (docs omit it; without it -> 401 NOT_AUTHORIZED)
    payload = {"iss": ISSUER, "iat": now, "exp": now + 1200, "aud": "appstoreconnect-v1"}
    return jwt.encode(payload, open(P8).read(), algorithm="ES256", headers={"kid": KEY_ID})

def req(path, method="GET", body=None):
    r = urllib.request.Request(BASE + path, method=method,
        data=json.dumps(body).encode() if body else None,
        headers={"Authorization": "Bearer " + jwt_token(), "Content-Type": "application/json"})
    with urllib.request.urlopen(r) as resp:
        return json.load(resp) if method == "GET" else json.load(resp)

def main():
    tok = jwt_token()
    apps = req(f"/v1/apps?filter[bundleId]={BUNDLE}")["data"]
    assert apps, "app not found"
    app_id = apps[0]["id"]
    infos = req(f"/v1/apps/{app_id}/appInfos")["data"]
    assert infos, "appInfo not found"
    info_id = infos[0]["id"]
    locs = req(f"/v1/appInfos/{info_id}/appInfoLocalizations")["data"]
    targets = {
        "ko":    {"subtitle": "사진 찍으면 단어장, 오프라인 학습",
                  "keywords": "일본어공부,jlpt,한자공부,히라가나,가타카나,오프라인일본어,사진단어장,일본어단어장,jlpt단어장,일본어문법"},
        "vi":    {"subtitle": "Học tiếng Nhật, JLPT, hán tự",
                  "keywords": "học tiếng nhật,jlpt,học kanji,tiếng nhật,ngữ pháp,học hán tự,kanji,ôn thi jlpt,từ vựng"},
        "ru":    {"subtitle": "Японский с нуля: JLPT и кандзи",
                  "keywords": "японский язык,учить японский,японский с нуля,jlpt,кандзи,хирагана,катакана,офлайн японский"},
        "en-US": {"subtitle": "Japanese offline: JLPT & kanji",
                  "keywords": "learn japanese,japanese dictionary,japanese reading,jlpt,kanji,hiragana,japanese ocr,offline japanese"},
    }
    for loc in locs:
        code, lid = loc["attributes"]["locale"], loc["id"]
        if code not in targets:
            continue
        cur = loc["attributes"]
        print(f"[{code}] before: subtitle={cur.get('subtitle')!r} keywords={cur.get('keywords')!r}")
        if "--dry-run" in sys.argv:
            print(f"[{code}] would: subtitle={targets[code]['subtitle']!r} keywords={targets[code]['keywords']!r}")
            continue
        for k, v in targets[code].items():
            assert len(v) <= (30 if k == "subtitle" else 100), f"{code}/{k} too long: {len(v)}"
        body = {"data": {"type": "appInfoLocalizations", "id": lid,
                         "attributes": {"subtitle": targets[code]["subtitle"],
                                        "keywords": targets[code]["keywords"]}}}
        req(f"/v1/appInfoLocalizations/{lid}", method="PATCH", body=body)
        print(f"[{code}] PATCHED ✓")

if __name__ == "__main__":
    main()
