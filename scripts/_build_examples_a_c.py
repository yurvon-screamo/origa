"""Part of _build_examples_a.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
from pathlib import Path
from _bline_tokens import (
    KANA_RE,
    KANJI_RE,
    bline_forms,
    bline_ruby,
    bline_token_spans,
    spans_align,
)

def is_kana(s: str) -> bool:
    return bool(KANA_RE.search(s)) and not KANJI_RE.search(s)

class OldCorpusError(Exception):
    """The previous corpus is present but unreadable/inconsistent.

    A regeneration with carry-over needs a trustworthy previous corpus:
    silently falling back to compact ids here would shift every sentence id
    (breaking the immutable audio keys) and drop the chunk-stored ru/vi/ko
    translations — the exact failure class this mechanism exists to prevent.
    Fail loud instead; a genuinely absent corpus (fresh machine) is the only
    legitimate compact-fallback path.
    """

def read_old_corpus_index(out_dir: Path) -> tuple[set[int], int]:
    """Parse cdn/examples/index.json; return (referenced_sids, max_ref_sid).

    Raises OldCorpusError when the file does not parse or is semantically
    broken (words not an object, malformed word entries).
    """
    path = out_dir / "index.json"
    try:
        old_index = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as e:
        raise OldCorpusError(
            f"{path} is present but unreadable ({e}); "
            "fix or remove the previous corpus before regenerating"
        ) from e
    words = old_index.get("words")
    if not isinstance(words, dict):
        raise OldCorpusError(
            f"{path}: 'words' is missing or not an object; "
            "fix or remove the previous corpus before regenerating"
        )
    referenced: set[int] = set()
    max_sid = 0
    for v in words.values():
        if not isinstance(v, dict):
            raise OldCorpusError(
                f"{path}: malformed word entry (not an object); "
                "fix or remove the previous corpus before regenerating"
            )
        refs = v.get("refs", [])
        if not isinstance(refs, list):
            raise OldCorpusError(
                f"{path}: malformed refs (not an array); "
                "fix or remove the previous corpus before regenerating"
            )
        for r in refs:
            if not isinstance(r, list) or not r:
                continue  # empty ref list = word without examples (legitimate)
            try:
                sid = int(r[0])
            except (TypeError, ValueError) as e:
                raise OldCorpusError(
                    f"{path}: malformed ref element ({r!r}); "
                    "fix or remove the previous corpus before regenerating"
                ) from e
            referenced.add(sid)
            max_sid = max(max_sid, sid)
    return referenced, max_sid
