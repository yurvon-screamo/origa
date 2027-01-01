"""Part of audit_kanji_readings.py, extracted without behavior change (uwuwu#3493)."""

import json
import glob
from _cdn_corpus import corpus_dir

JLPT_GLOB = str(corpus_dir() / "well_known_set" / "jlpt_n*.json")


def load_jlpt_lists() -> dict[str, list[str]]:
    """Load JLPT lists → { 'N5': [words...], ... }."""
    jlpt: dict[str, list[str]] = {}
    for f in sorted(glob.glob(JLPT_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        level = data.get("level", "")
        words = data.get("words", [])
        if level and words:
            jlpt[level] = words
    return jlpt


def load_jlpt_word_set() -> set[str]:
    """Load all JLPT words into a single set for fast membership testing."""
    words: set[str] = set()
    for f in sorted(glob.glob(JLPT_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        words.update(data.get("words", []))
    return words
