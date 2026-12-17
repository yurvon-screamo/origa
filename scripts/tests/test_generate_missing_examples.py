"""Unit tests for ``generate_missing_examples.py`` index patching.

The examples index is self-hashed (``build_examples.py`` recipe: sha256
of the canonical body with ``h`` blanked). The filler patches ``words``
and ``s`` in place; the regression pinned here is that the patch must
recompute ``h`` — a patched index carrying the pre-patch hash fails its
own content check (uwuwu#2727).
"""

from __future__ import annotations

import hashlib
import json

import generate_missing_examples as gen


def _index(words, s):
    index = {"v": 1, "h": "", "words": words, "s": s}
    index["h"] = gen.index_self_hash(index)
    return index


def _expected_hash(index):
    body = json.dumps(
        {"v": index["v"], "h": "", "words": index["words"], "s": index["s"]},
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    )
    return hashlib.sha256(body.encode("utf-8")).hexdigest()


def test_index_self_hash_matches_build_recipe():
    index = _index({"本": {"refs": [[0, 0, 1]]}}, 5)
    assert index["h"] == _expected_hash(index)
    assert gen.index_self_hash(index) == index["h"]


def test_patched_index_recomputes_hash():
    index = _index({"本": {"refs": [[0, 0, 1]]}}, 5)
    stale = index["h"]
    # the filler's patch sequence: new word refs, new sentence count
    index["words"]["温い"] = {"refs": [[22414, 0, 2]]}
    index["words"] = dict(sorted(index["words"].items()))
    index["s"] = 6
    index["h"] = gen.index_self_hash(index)
    assert index["h"] != stale
    assert index["h"] == _expected_hash(index)
