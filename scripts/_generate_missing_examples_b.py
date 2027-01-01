"""Part of generate_missing_examples.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path
from build_examples import CHUNK_SIZE, index_self_hash
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _generate_missing_examples_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    atomic_write,  # noqa: F401
    word_offsets,  # noqa: F401
    RE_HANGUL,  # noqa: F401
    RE_CYR,  # noqa: F401
    RE_KANA,  # noqa: F401
    RE_CJK,  # noqa: F401
    RE_LATIN,  # noqa: F401
    RE_VI_MARK,  # noqa: F401
    detect_language,  # noqa: F401
)


def write_corpus(
    data_dir: Path, index_path: Path, all_rows: list[dict], index: dict
) -> None:
    """Rewrite chunks + index after generation appended rows.

    Chunks are grouped by sid range (``row["i"] // CHUNK_SIZE``), mirroring
    build_examples.py: the client locates a row in file ``sid // 1000``, so
    slicing the flat row list by position would strand rows in wrong files
    whenever the sid space has gaps (dedup holes). Rows are sorted by ``i``
    inside each chunk; chunk files no row maps to are removed (the builder
    wipes stale chunks the same way). The index gets ``s`` = row count and
    a recomputed self-hash via the shared build_examples recipe.
    """
    chunks_map: dict[int, list[dict]] = {}
    for row in all_rows:
        chunks_map.setdefault(row["i"] // CHUNK_SIZE, []).append(row)
    for stale in data_dir.glob("s*.json"):
        try:
            cn = int(stale.stem[1:])
        except ValueError:
            continue
        if cn not in chunks_map:
            stale.unlink()
    for cn in sorted(chunks_map):
        chunk = sorted(chunks_map[cn], key=lambda r: r["i"])
        atomic_write(
            data_dir / f"s{cn:04d}.json",
            json.dumps(chunk, ensure_ascii=False, separators=(",", ":")),
        )
    index["s"] = len(all_rows)
    index["h"] = index_self_hash(index)
    atomic_write(
        index_path,
        json.dumps(index, ensure_ascii=False, sort_keys=True, separators=(",", ":")),
    )
