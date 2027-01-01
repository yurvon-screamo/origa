"""Part of translate_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import numpy as np
import requests

EMB_URL = "http://127.0.0.1:8090/v1/embeddings"


def embed(texts: list[str], prefix: str) -> dict[str, np.ndarray]:
    """e5b embeddings with the judge-v3 `query:`/`passage:` prefixes."""
    out: dict[str, np.ndarray] = {}
    for s in range(0, len(texts), 64):
        chunk = texts[s : s + 64]
        payload = [(prefix + t)[:1000] for t in chunk]
        r = requests.post(EMB_URL, json={"model": "e5b", "input": payload}, timeout=600)
        r.raise_for_status()
        for t, item in zip(chunk, r.json()["data"]):
            out[t] = np.asarray(item["embedding"], dtype=np.float32)
    return out
