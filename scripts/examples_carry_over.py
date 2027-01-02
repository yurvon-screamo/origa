"""Applying the carry-over: stable ids and carried translations.

build_sid_map assigns each newly parsed sentence its previous corpus
id when the same text existed there (1:1, smallest old sid), else a
fresh id above the old index max. build_out_rows rides the previous
ru/vi/ko translations onto carried rows; new rows ship without them.
index_self_hash is the index recipe the filler shares.
"""

from __future__ import annotations

import hashlib
import json

CHUNK_SIZE = 1000  # sentences per data chunk


def index_self_hash(index: dict) -> str:
    """Self-hash of the examples index: sha256 of the canonical rendering
    (sorted keys, compact separators) with ``h`` blanked out. Single
    source of the recipe — the stage-3 filler
    (``generate_missing_examples.py``) imports it so a patched index
    carries the same hash a fresh build would stamp."""
    body = json.dumps(
        {
            "v": index["v"],
            "h": "",
            "words": index["words"],
            "s": index["s"],
        },
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    )
    return hashlib.sha256(body.encode("utf-8")).hexdigest()


def build_sid_map(
    sentences: list[dict],
    used_sids: list[int],
    old_x_to_sid: dict[str, int],
    max_old_index_sid: int,
) -> tuple[dict[int, int], dict[str, int]]:
    """Map each newly-parsed sid to a carried (old) or fresh id.

    Returns (sid_map, stats) where stats = {"carried", "new"}.
    """
    sid_map: dict[int, int] = {}
    stats = {"carried": 0, "new": 0}
    next_new_id = max_old_index_sid + 1 if max_old_index_sid > 0 else 1
    # if no old corpus, start compact ids at 0 to mirror legacy behaviour
    if max_old_index_sid == 0 and not old_x_to_sid:
        next_new_id = 0
    used_old_sids: set[int] = set()
    for sid in used_sids:
        x = sentences[sid]["x"]
        old_sid = old_x_to_sid.get(x)
        # an old sid can be claimed by only one new sentence (1:1 carry);
        # a duplicate x on the new side (or an already-claimed old sid)
        # falls through to a fresh id.
        if old_sid is not None and old_sid not in used_old_sids:
            sid_map[sid] = old_sid
            used_old_sids.add(old_sid)
            stats["carried"] += 1
        else:
            sid_map[sid] = next_new_id
            next_new_id += 1
            stats["new"] += 1
    return sid_map, stats


def build_out_rows(
    sentences: list[dict],
    used_sids: list[int],
    sid_map: dict[int, int],
    old_x_to_sid: dict[str, int],
    old_sid_to_tr: dict[int, dict[str, str]],
) -> list[dict]:
    """Build the output chunk rows, riding carried translations along.

    A row carried from the previous corpus keeps its ru/vi/ko translations;
    genuinely new rows ship without them (the client falls back to English).
    """
    rows = []
    for sid in used_sids:
        s = sentences[sid]
        row = {"i": sid_map[sid], "x": s["x"], "en": s["en"], "f": s["f"]}
        old_sid = old_x_to_sid.get(s["x"])
        if old_sid is not None and old_sid in old_sid_to_tr:
            for L in ("ru", "vi", "ko"):
                v = old_sid_to_tr[old_sid].get(L)
                if v is not None:
                    row[L] = v
        rows.append(row)
    return rows
