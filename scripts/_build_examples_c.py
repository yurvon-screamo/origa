"""Part of build_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
from collections.abc import Iterator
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
from _build_examples_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CDN,  # noqa: F401
    _aligned_offset,  # noqa: F401
    load_popular_words,  # noqa: F401
    read_old_corpus_chunk_maps,  # noqa: F401
)

MAX_SENT_CHARS = 60  # textbook register: short, self-contained

MIN_SENT_CHARS = 6

SENT_END = ("。", "？", "！", "！?", "？？")

RE_GENDER_TAG = re.compile(r"\s*\[[MF]\]")

RE_ID_TAG = re.compile(r"#ID=\S+$")

RE_TRAIL_WS = re.compile(r"\s+")


def clean_en(en: str) -> str:
    en = RE_ID_TAG.sub("", en)
    en = RE_GENDER_TAG.sub("", en)
    return RE_TRAIL_WS.sub(" ", en).strip()


def _iter_examples(path: Path) -> Iterator[tuple[int, dict, str | None]]:
    """Yield (sid, sentence, B-line) for every valid Tanaka A-line.

    A-line without a following B-line yields with None: sentences[sid] must
    stay aligned with the sequential id even if a corpus dump skips a B-line.
    """
    sid = 0
    pending: tuple[int, dict] | None = None
    with path.open(encoding="utf-8") as fh:
        for raw in fh:
            if raw.startswith("A: "):
                if pending is not None:
                    yield pending[0], pending[1], None
                    pending = None
                a_part, _, en_part = raw[3:].partition("\t")
                ja = a_part.strip()
                ok = MIN_SENT_CHARS <= len(ja) <= MAX_SENT_CHARS and ja.endswith(
                    SENT_END
                )
                if ok:
                    sentence = {
                        "id": sid,
                        "x": ja,
                        "en": clean_en(en_part.strip()),
                        "f": [],
                    }
                    pending = (sid, sentence)
                    sid += 1
                continue
            if raw.startswith("B: ") and pending is not None:
                yield pending[0], pending[1], raw[3:]
                pending = None
    if pending is not None:
        yield pending[0], pending[1], None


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
