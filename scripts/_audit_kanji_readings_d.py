"""Part of audit_kanji_readings.py, extracted without behavior change (uwuwu#3493)."""

import json
import glob
from _cdn_corpus import corpus_dir

CHUNK_GLOB = str(corpus_dir() / "dictionary" / "chunk_*.json")


def load_chunks() -> dict[str, dict]:
    """Load all chunk files → { word: { english_translation, russian_translation } }."""
    chunks: dict[str, dict] = {}
    for f in sorted(glob.glob(CHUNK_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        for word, entry in data.items():
            chunks[word] = entry
    return chunks
