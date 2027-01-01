"""Part of _build_examples_b.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
import sys
from _bline_tokens import (
    KANA_RE,
    KANJI_RE,
    bline_forms,
    bline_ruby,
    bline_token_spans,
    spans_align,
)
from _cdn_corpus import corpus_dir

CDN = corpus_dir()

def _aligned_offset(ja: str, w: str, spans: list[tuple[int, int]]) -> list[int] | None:
    """First occurrence of w whose endpoints both land on token boundaries."""
    start = 0
    while (idx := ja.find(w, start)) != -1:
        if spans_align(idx, idx + len(w), spans):
            return [idx, idx + len(w)]
        start = idx + 1
    return None

def load_popular_words() -> dict[str, str]:
    """word -> JLPT level ('' when unknown). Union of all well_known_set files."""
    words: dict[str, str] = {}
    for f in sorted((CDN / "well_known_set").rglob("*.json")):
        try:
            d = json.loads(f.read_text(encoding="utf-8"))
        except (json.JSONDecodeError, OSError) as e:
            print(f"WARN: skipping unreadable set {f}: {e}", file=sys.stderr)
            continue
        if isinstance(d, dict) and isinstance(d.get("words"), list):
            level = d.get("level", "")
            for w in d["words"]:
                if isinstance(w, str) and w:
                    words.setdefault(w, level if isinstance(level, str) else "")
    return words
