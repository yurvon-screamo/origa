"""Corpus inputs of the examples build: popular words and furigana forms.

load_popular_words unions every well_known_set file into
word -> JLPT level (unreadable files warn and skip). load_furigana
reads JmdictFurigana into form->readings and reading->forms indexes
the matcher expands word candidates through.
"""

from __future__ import annotations

import json
import sys
from collections import defaultdict

from _cdn_corpus import corpus_dir

CDN = corpus_dir()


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


def load_furigana() -> tuple[dict[str, set[str]], dict[str, set[str]]]:
    """JmdictFurigana: (form->readings, reading->forms)."""
    fwd: dict[str, set[str]] = defaultdict(set)
    rev: dict[str, set[str]] = defaultdict(set)
    f = CDN / "dictionaries" / "JmdictFurigana.txt"
    with f.open(encoding="utf-8-sig") as fh:
        for line in fh:
            p = line.rstrip("\n").split("|")
            if len(p) >= 2 and p[0] and p[1]:
                fwd[p[0]].add(p[1])
                rev[p[1]].add(p[0])
    return fwd, rev
