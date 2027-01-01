"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _build_examples_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    is_kana,  # noqa: F401
    OldCorpusError,  # noqa: F401
    read_old_corpus_index,  # noqa: F401
    parse_old_chunk_row,  # noqa: F401
)
from _build_examples_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CDN,  # noqa: F401
    _aligned_offset,  # noqa: F401
    load_popular_words,  # noqa: F401
)


def read_old_corpus_chunk_maps(
    out_dir: Path, referenced: set[int]
) -> tuple[dict[int, str], dict[str, int], dict[int, dict[str, str]]]:
    """Scan data/s*.json for referenced rows; build the carry maps.

    Raises OldCorpusError when a chunk file exists but does not parse.
    Collision policy for duplicate x: smallest old_sid wins.
    """
    old_sid_to_x: dict[int, str] = {}
    old_x_to_sid: dict[str, int] = {}
    old_sid_to_tr: dict[int, dict[str, str]] = {}
    for cf in sorted(out_dir.glob("data/s*.json")):
        try:
            rows = json.loads(cf.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as e:
            raise OldCorpusError(
                f"{cf} is present but unreadable ({e}); "
                "fix or remove the previous corpus before regenerating"
            ) from e
        if not isinstance(rows, list):
            raise OldCorpusError(f"{cf}: expected a JSON array of rows")
        for row in rows:
            parsed = parse_old_chunk_row(row, referenced)
            if parsed is None:
                continue
            sid, x, tr = parsed
            old_sid_to_x[sid] = x
            if x not in old_x_to_sid or sid < old_x_to_sid[x]:
                old_x_to_sid[x] = sid
            if tr:
                old_sid_to_tr[sid] = tr
    return old_sid_to_x, old_x_to_sid, old_sid_to_tr
