"""The previous examples corpus: carry-over of stable sentence ids.

A regeneration keeps the previous corpus's sentence ids (and the
ru/vi/ko translations stored in its chunks) for every sentence whose
text already existed; only genuinely new sentences get fresh ids above
the old index's max. A PRESENT but unreadable/inconsistent previous
corpus fails loud (OldCorpusError): regenerating over it would shift
every id and drop the translations. A fully absent corpus (fresh
machine) is the only legitimate compact-fallback path.
"""

from __future__ import annotations

import json
from pathlib import Path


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


def read_old_corpus(
    out_dir: Path,
) -> tuple[dict[int, str], dict[str, int], dict[int, dict[str, str]], int, bool]:
    """Read the previous corpus for carry-over of stable sentence ids.

    Returns (old_sid_to_x, old_x_to_sid, old_sid_to_tr, max_old_index_sid,
    corpus_present). Only INDEX-REFERENCED sentences are included: filler
    sentences (generate_missing_examples.py) have no refs in index.json and
    are dead weight, so they are deliberately dropped here. Collision policy
    for duplicate x: smallest old_sid wins.

    Fully absent corpus (fresh machine) returns empty structures with
    corpus_present=False — the only legitimate compact-fallback path. ANY
    present part (index.json or chunk files) means the corpus exists:
    a missing counterpart, an unreadable file, or refs without matching
    rows raises OldCorpusError — regenerating over a half-corpus would
    silently shift every sentence id (breaking the immutable audio keys)
    and drop the chunk-stored translations.
    """
    old_index_path = out_dir / "index.json"
    old_chunks = sorted(out_dir.glob("data/s*.json"))
    corpus_present = old_index_path.exists() or bool(old_chunks)
    if not corpus_present:
        return {}, {}, {}, 0, False

    if not old_index_path.exists():
        raise OldCorpusError(
            f"{old_index_path} is missing while {len(old_chunks)} chunk "
            "file(s) exist; the previous corpus is incomplete — "
            "fix or re-materialize it from prod before regenerating"
        )
    referenced, max_old_index_sid = read_old_corpus_index(out_dir)
    old_sid_to_x, old_x_to_sid, old_sid_to_tr = read_old_corpus_chunk_maps(
        out_dir, referenced
    )
    if referenced and not old_x_to_sid:
        raise OldCorpusError(
            f"index.json references {len(referenced)} sentence(s) but no "
            "matching chunk rows were read; the previous corpus is "
            "incomplete — fix or re-materialize it from prod before "
            "regenerating"
        )
    return old_sid_to_x, old_x_to_sid, old_sid_to_tr, max_old_index_sid, True
