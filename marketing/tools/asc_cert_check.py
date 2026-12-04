#!/usr/bin/env python3
"""ASC-часы Origa: read-only чек App Store Connect (PLA + сроки сертификатов/профилей).

Креды: marketing/.env (ASC_KEY_ID, ASC_ISSUER_ID, ASC_PRIVATE_KEY_PATH —
путь относительно marketing/), ключи в marketing/keys/ (инвентарь: Деплоймент-док
origa). Только GET-запросы. Никогда не печатает ключи/JWT.

Exit codes:
  0 — всё живо, ничего не истекает раньше 30 дней
  1 — есть сертификат/профиль со сроком < 30 дней (список в stdout)
  2 — PLA/agreement-блокировка ASC (403 FORBIDDEN_ERROR.PLA_NOT_ACCEPTED и т.п.)
  3 — другая ошибка (сеть/авторизация/не найдены креды)
"""
from __future__ import annotations

import base64
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

MARKETING = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
ASC = "https://api.appstoreconnect.apple.com/v1"
WARN_DAYS = 30


def _b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def _der_to_raw(der: bytes) -> bytes:
    idx = 0
    assert der[idx] == 0x30
    idx += 1
    total_len = der[idx]
    if total_len & 0x80:
        idx += 1 + (total_len & 0x7F)
    else:
        idx += 1
    assert der[idx] == 0x02
    idx += 1
    r_len = der[idx]
    idx += 1
    r = int.from_bytes(der[idx : idx + r_len], "big")
    idx += r_len
    assert der[idx] == 0x02
    idx += 1
    s_len = der[idx]
    idx += 1
    s = int.from_bytes(der[idx : idx + s_len], "big")
    return r.to_bytes(32, "big") + s.to_bytes(32, "big")


def create_es256_jwt(key_path: str, key_id: str, issuer_id: str) -> str:
    header = {"alg": "ES256", "kid": key_id, "typ": "JWT"}
    now = int(time.time())
    payload = {
        "iss": issuer_id,
        "iat": now,
        "exp": now + 900,
        "aud": "appstoreconnect-v1",
    }
    signing_input = (
        _b64url(json.dumps(header, separators=(",", ":")).encode())
        + "."
        + _b64url(json.dumps(payload, separators=(",", ":")).encode())
    ).encode()
    with tempfile.NamedTemporaryFile(delete=False) as tmp:
        tmp.write(signing_input)
        tmp_path = tmp.name
    try:
        result = subprocess.run(
            ["openssl", "dgst", "-sha256", "-sign", key_path, tmp_path],
            capture_output=True,
            check=True,
        )
    finally:
        os.unlink(tmp_path)
    return f"{signing_input.decode()}.{_b64url(_der_to_raw(result.stdout))}"


def load_env(path: str) -> dict:
    env = {}
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, _, v = line.partition("=")
                env[k.strip()] = v.strip().strip('"').strip("'")
    return env


def api(jwt: str, path: str):
    req = urllib.request.Request(f"{ASC}{path}")
    req.add_header("Authorization", f"Bearer {jwt}")
    req.add_header("Accept", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as exc:
        try:
            return exc.code, json.loads(exc.read())
        except Exception:
            return exc.code, {}


def decode_cms(content_b64: str) -> bytes:
    raw = base64.b64decode(content_b64)
    with tempfile.NamedTemporaryFile(delete=False) as f:
        f.write(raw)
        p = f.name
    try:
        for cmd in (
            ["openssl", "smime", "-inform", "DER", "-verify", "-in", p,
             "-noverify", "-nosigs"],
            ["openssl", "cms", "-inform", "DER", "-verify", "-in", p,
             "-noverify", "-nosigs"],
        ):
            r = subprocess.run(cmd, capture_output=True)
            if r.returncode == 0 and r.stdout:
                return r.stdout
        return b""
    finally:
        os.unlink(p)


def plist_field(plist: bytes, key: str) -> str | None:
    m = re.search(
        rb"<key>" + key.encode() + rb"</key>\s*<(?:date|string)>([^<]+)<",
        plist,
    )
    return m.group(1).decode() if m else None


def parse_iso(s: str) -> time.struct_time:
    return time.strptime(s[:19], "%Y-%m-%dT%H:%M:%S")


def main() -> int:
    env_path = os.path.join(MARKETING, ".env")
    if not os.path.isfile(env_path):
        print(f"ERROR: {env_path} не найден (креды ASC)")
        return 3
    env = load_env(env_path)
    try:
        key_id = env["ASC_KEY_ID"]
        issuer = env["ASC_ISSUER_ID"]
        key_path = env["ASC_PRIVATE_KEY_PATH"]
    except KeyError as e:
        print(f"ERROR: в marketing/.env нет {e}")
        return 3
    if not os.path.isabs(key_path):
        key_path = os.path.join(MARKETING, key_path)
    if not os.path.isfile(key_path):
        print(f"ERROR: ключ не найден: {key_path}")
        return 3

    try:
        jwt = create_es256_jwt(key_path, key_id, issuer)
    except Exception as exc:
        print(f"ERROR: JWT не собрался: {exc}")
        return 3

    code, data = api(jwt, "/certificates?limit=200")
    if code == 403:
        errs = data.get("errors", [{}])
        codes = "; ".join(e.get("code", "?") for e in errs)
        detail = errs[0].get("detail", "")
        print(f"ASC ЗАБЛОКИРОВАН (HTTP 403, {codes})")
        print(detail)
        if "PLA" in codes or "AGREEMENT" in codes.upper() or "License" in detail:
            print(
                "-> Program License Agreement не принят Account Holder'ом. "
                "Лечение: appstoreconnect.apple.com -> Agreements, Tax, and "
                "Banking -> Review and Accept. Пока не принят — Apple-контур "
                "(профили, сертификаты, аплоады) стоит."
            )
            return 2
        print("-> Неизвестная 403-блокировка, разбираться вручную.")
        return 3
    if code != 200:
        print(f"ERROR: /certificates HTTP {code}: {str(data)[:500]}")
        return 3

    now = time.time()
    expiring = []

    print("== Сертификаты ASC ==")
    for c in data.get("data", []):
        a = c.get("attributes", {})
        exp = a.get("expirationDate", "")
        print(f"- {a.get('certificateType', '?'):26s} "
              f"{a.get('displayName', '?'):30s} expires={exp}")
        if exp:
            days = (time.mktime(parse_iso(exp)) - now) / 86400
            if days < WARN_DAYS:
                expiring.append(
                    f"сертификат {a.get('displayName')} "
                    f"({a.get('certificateType')}) истекает {exp} "
                    f"(через {days:.0f} дн.)"
                )

    print("== Профили ASC ==")
    code, data = api(
        jwt,
        "/profiles?limit=200&fields[profiles]=name,profileState,profileType,"
        "platform,createdDate,expirationDate,profileContent",
    )
    if code == 200:
        for p in data.get("data", []):
            a = p.get("attributes", {})
            exp = a.get("expirationDate") or "-"
            if not exp and a.get("profileContent"):
                plist = decode_cms(a["profileContent"])
                if plist:
                    exp = plist_field(plist, "ExpirationDate") or "-"
            state = a.get("profileState", "?")
            print(f"- [{state:8s}] {a.get('profileType', '?'):20s} "
                  f"'{a.get('name', '?')}' expires={exp}")
            if exp and exp != "-":
                days = (time.mktime(parse_iso(exp)) - now) / 86400
                if days < WARN_DAYS:
                    expiring.append(
                        f"профиль '{a.get('name')}' ({a.get('profileType')}) "
                        f"истекает {exp} (через {days:.0f} дн.)"
                    )
    else:
        print(f"WARNING: /profiles HTTP {code}")

    if expiring:
        print("\n!! ИСТЕКАЕТ РАНЬШЕ %d ДНЕЙ:" % WARN_DAYS)
        for e in expiring:
            print(f"!! {e}")
        return 1

    print(f"\nOK: PLA принят, ничего не истекает раньше {WARN_DAYS} дней")
    return 0


if __name__ == "__main__":
    sys.exit(main())
