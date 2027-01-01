"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""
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
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _build_examples_a_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    is_kana,
    OldCorpusError,
    read_old_corpus_index,
)





def parse_old_chunk_row(
    row: object, referenced: set[int]
) -> tuple[int, str, dict[str, str]] | None:
    """Extract (sid, x, translations) from one old chunk row.

    Returns None for rows not worth carrying: malformed ids, filler
    (unreferenced — generate_missing_examples.py rows that never got index
    refs and are unreachable by clients), or rows without usable text.
    """
    if not isinstance(row, dict):
        return None
    try:
        sid = int(row["i"])
    except (KeyError, TypeError, ValueError):
        return None
    if sid not in referenced:
        return None
    x = row.get("x", "")
    if not isinstance(x, str) or not x:
        return None
    tr: dict[str, str] = {}
    for L in ("ru", "vi", "ko"):
        v = row.get(L)
        if isinstance(v, str) and v.strip():
            tr[L] = v
    return sid, x, tr
