#!/usr/bin/env python3
"""RuStore weekly slice: auth -> rating -> reviews. Needs marketing/.env + keys/."""
import base64
import datetime
import json
import os
import sys
import urllib.request

from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives.serialization import load_der_private_key, load_pem_private_key

ENV_PATH = os.path.expanduser("~/origa/marketing/.env")
KEYS_ROOT = os.path.expanduser("~/origa/marketing")
PKG = "net.uwuwu.origa"

if not os.path.exists(ENV_PATH):
    sys.exit(f"No {ENV_PATH} — создать из .env.example и заполнить RUSTORE_*")

env = {}
for line in open(ENV_PATH):
    if "=" in line and not line.strip().startswith("#"):
        k, v = line.split("=", 1)
        env[k.strip()] = v.strip().strip('"').strip("'")

KEY_ID = env.get("RUSTORE_KEY_ID")
rel_path = env.get("RUSTORE_PRIVATE_KEY_PATH")
if not KEY_ID or not rel_path:
    sys.exit("RUSTORE_KEY_ID / RUSTORE_PRIVATE_KEY_PATH не заданы в .env")

key_path = rel_path if os.path.isabs(rel_path) else os.path.join(KEYS_ROOT, rel_path)
if not os.path.exists(key_path):
    sys.exit(f"Приватный ключ не найден: {key_path}")

key_bytes = base64.b64decode(open(key_path).read().strip())
try:
    key = load_pem_private_key(key_bytes, password=None)
except Exception:
    key = load_der_private_key(key_bytes, password=None)

# ISO-8601 с миллисекундами; допуск сервера ±60с — UTC надёжен без привязки к MSK
ts = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")
msg = (KEY_ID + ts).encode()
sig = base64.b64encode(key.sign(msg, padding.PKCS1v15(), hashes.SHA512())).decode()

body = json.dumps({"keyId": KEY_ID, "timestamp": ts, "signature": sig}).encode()
req = urllib.request.Request("https://public-api.rustore.ru/public/auth", data=body,
                             headers={"Content-Type": "application/json"})
with urllib.request.urlopen(req, timeout=15) as r:
    jwe = json.load(r)["body"]["jwe"]
print("auth OK, ttl 900s")


def get(url):
    req = urllib.request.Request(url, headers={"Public-Token": jwe})
    with urllib.request.urlopen(req, timeout=15) as r:
        return json.load(r)


stat = get(f"https://public-api.rustore.ru/public/v1/application/{PKG}/comment/statistic")
print("RATING:", json.dumps(stat.get("body", {}), ensure_ascii=False))

fb = get(f"https://public-api.rustore.ru/public/v1/application/{PKG}/feedback")
b = fb.get("body")
items = b if isinstance(b, list) else []
print("FEEDBACK (text reviews):", len(items))
for f in items[:5]:
    rating = f.get("rating") or f.get("evaluation")
    print("-", str(f.get("text", ""))[:80], "| rating:", rating)
