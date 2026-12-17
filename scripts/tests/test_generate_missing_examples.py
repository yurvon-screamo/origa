"""Tests for ``generate_missing_examples.py`` corpus writing (uwuwu#2727).

The filler used to rewrite chunks by flat-list position and patch the
index without recomputing its self-hash. Both defects shipped a corpus
the client cannot read: the client locates a row in file ``sid // 1000``
and the index is self-hashed (sha256 of the canonical body with ``h``
blanked). These tests drive the production write path (``write_corpus``,
the same function ``main()`` calls) on a gapped sid space like the real
corpus, so removing either the sid-range grouping or the hash recompute
turns them red. The hash recipe has a single source in
``build_examples.py``; the filler imports it.
"""

from __future__ import annotations

import hashlib
import json

import build_examples
import generate_missing_examples as gen


def _row(i):
    return {
        "i": i,
        "x": f"文{i}。",
        "en": "",
        "ru": "r",
        "vi": "v",
        "ko": "k",
        "f": [],
        "w": "語",
    }


def test_filler_uses_builder_hash_recipe():
    # one source of truth: the filler must not carry its own copy
    assert gen.index_self_hash is build_examples.index_self_hash


def test_builder_hash_matches_documented_recipe():
    index = {"v": 1, "h": "ignored", "words": {"語": {"refs": [[1, 0, 1]]}}, "s": 7}
    body = json.dumps(
        {"v": 1, "h": "", "words": index["words"], "s": 7},
        ensure_ascii=False,
        sort_keys=True,
        separators=(",", ":"),
    )
    expected = hashlib.sha256(body.encode("utf-8")).hexdigest()
    assert build_examples.index_self_hash(index) == expected


def test_write_corpus_groups_by_sid_range_and_rehashes(tmp_path):
    data_dir = tmp_path / "data"
    data_dir.mkdir()
    index_path = tmp_path / "index.json"
    # gapped sid space (dedup holes), like the real corpus
    rows = [_row(i) for i in (22414, 0, 1500, 999, 1000, 1)]
    index = {
        "v": 1,
        "h": "stale",
        "words": {
            "語": {"refs": [[22414, 0, 1], [1500, 0, 1], [0, 0, 1]]},
        },
        "s": 0,
    }

    gen.write_corpus(data_dir, index_path, rows, index)

    def chunk_ids(cn):
        part = json.loads((data_dir / f"s{cn:04d}.json").read_text(encoding="utf-8"))
        return [r["i"] for r in part]

    # chunks by sid range, sorted by i — not flat-list position
    assert chunk_ids(0) == [0, 1, 999]
    assert chunk_ids(1) == [1000, 1500]
    assert chunk_ids(22) == [22414]

    # every index ref resolves through the client path: file sid//1000
    # must hold the row with that sid
    written = json.loads(index_path.read_text(encoding="utf-8"))
    for sid, _start, _end in written["words"]["語"]["refs"]:
        assert sid in chunk_ids(sid // 1000)

    # index rehashed by the builder recipe; stale value replaced
    assert written["h"] != "stale"
    assert written["h"] == build_examples.index_self_hash(written)
    assert written["s"] == len(rows)


def test_main_fails_when_llm_unavailable(tmp_path, monkeypatch):
    # A run whose every generation attempt fails must exit nonzero —
    # exit 0 with "generated sentences: 0" is a false green (the corpus
    # is rewritten byte-identical, so nothing downstream notices).
    corpus = tmp_path / "cdn"
    (corpus / "well_known_set").mkdir(parents=True)
    (corpus / "well_known_set" / "n5.json").write_text(
        json.dumps({"words": ["語彙"], "level": "N5"}), encoding="utf-8"
    )
    data_dir = corpus / "examples" / "data"
    data_dir.mkdir(parents=True)
    index_path = corpus / "examples" / "index.json"
    index_path.write_text(
        json.dumps({"v": 1, "h": "", "words": {}, "s": 0}), encoding="utf-8"
    )
    monkeypatch.setenv("ORIGA_CDN_DIR", str(corpus))
    monkeypatch.setattr(gen, "DATA", data_dir)
    monkeypatch.setattr(gen, "INDEX", index_path)

    def boom(*args, **kwargs):
        raise ConnectionError("tr600k down")

    monkeypatch.setattr(gen, "call_chat", boom)
    assert gen.main() == 1


def test_write_corpus_removes_stale_chunk_files(tmp_path):
    data_dir = tmp_path / "data"
    data_dir.mkdir()
    # leftover from a buggy position-sliced run: no row maps to chunk 29
    (data_dir / "s0029.json").write_text("[]", encoding="utf-8")
    index = {"v": 1, "h": "", "words": {}, "s": 0}

    gen.write_corpus(data_dir, tmp_path / "index.json", [_row(5)], index)

    assert not (data_dir / "s0029.json").exists()
    assert (data_dir / "s0000.json").exists()
