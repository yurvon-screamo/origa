#!/usr/bin/env python3
"""Build cdn/examples/ — textbook example sentences for popular words.

Sources (issue #528):
  1. Tanaka Corpus / WWWJDIC examples.utf (~148k ja-en pairs, CC-BY) —
     B-lines carry a headword index used for word matching.
  2. Boundary-checked substring pass for compound words the index misses:
     a raw find() hit is kept only when its span aligns with Tanaka token ends.

Outputs (all under cdn/examples/):
  index.json        {"v","h","words": {word: {"refs": [[sid, start, end]..]}},
                     "s": sentence_count}
  data/sNNNN.json   [{"i","x","en","f"}] — deduped sentences, ~1000 per chunk,
                    translations ru/vi/ko are carried over from the previous
                    corpus (or added later by translate_examples.py)

Deterministic: sorted iteration. Sentence ids are STABLE across regenerations
via carry-over: a sentence whose text already existed in the previous corpus
keeps its previous id (so the immutable, id-addressed audio keys
`examples/audio/{id}.opus` and the ru/vi/ko translations inside the chunks
survive a regeneration); only genuinely new sentences get fresh ids above the
old index's max sid. Requires the previous corpus (index.json + data/*.json)
to be present in cdn/examples/; otherwise falls back to compact ids with a
warning. A PRESENT but unreadable/inconsistent previous corpus fails loud
(OldCorpusError): regenerating over it would shift every id and drop the
translations. Re-running with the same inputs yields identical bytes.

The word→sentence matching result is cached to /tmp/opencode/examples_matches.json
for the translation pipeline.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import urllib.request
from collections import defaultdict
from collections.abc import Iterator
from pathlib import Path
from _bline_tokens import (
    KANA_RE,
    KANJI_RE,
    bline_forms,
    bline_ruby,
    bline_token_spans,
    spans_align,
)
from _cdn_corpus import corpus_dir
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
from _build_examples_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MAX_SENT_CHARS,  # noqa: F401
    MIN_SENT_CHARS,  # noqa: F401
    SENT_END,  # noqa: F401
    RE_GENDER_TAG,  # noqa: F401
    RE_ID_TAG,  # noqa: F401
    RE_TRAIL_WS,  # noqa: F401
    clean_en,  # noqa: F401
    _iter_examples,  # noqa: F401
    read_old_corpus,  # noqa: F401
)
from _build_examples_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    load_furigana,  # noqa: F401
    _build_form_to_word,  # noqa: F401
    parse_and_match,  # noqa: F401
)
from _build_examples_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    index_self_hash,  # noqa: F401
    build_sid_map,  # noqa: F401
    build_out_rows,  # noqa: F401
)
from _build_examples_f import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    EXAMPLES_URL,  # noqa: F401
    ensure_examples_file,  # noqa: F401
)
from build_examples_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MAX_PER_WORD,  # noqa: F401
    select_for_words,  # noqa: F401
)


REPO = Path(__file__).resolve().parent.parent
DEFAULT_WORK = Path("/tmp/opencode")

CHUNK_SIZE = 1000  # sentences per data chunk


# [M]/[F] gender tags and #ID= suffixes in Tanaka English translations


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--examples",
        type=Path,
        default=None,
        help="path to the unpacked examples.utf (default: <work>/examples.utf)",
    )
    ap.add_argument(
        "--work",
        type=Path,
        default=DEFAULT_WORK,
        help="scratch dir for the downloaded corpus and the match cache",
    )
    args = ap.parse_args()
    global WORK
    WORK = args.work
    examples_path = args.examples or (WORK / "examples.utf")

    WORK.mkdir(parents=True, exist_ok=True)
    ensure_examples_file(examples_path)

    words = load_popular_words()
    print(f"popular words: {len(words)}", flush=True)

    sentences, matches = parse_and_match(words, examples_path)
    print(
        f"sentences parsed: {len(sentences)}; words matched: {len(matches)}", flush=True
    )

    sel = select_for_words(sentences, matches, words)
    covered = len(sel)
    full = sum(1 for v in sel.values() if len(v) >= 3)
    print(f"coverage: >=1: {covered}/{len(words)} | >=3: {full}", flush=True)

    # --- Carry-over of stable sentence ids (post-#929 regeneration) -------
    # See read_old_corpus / build_sid_map / build_out_rows helpers above.
    out_dir = CDN / "examples"
    (out_dir / "data").mkdir(parents=True, exist_ok=True)

    try:
        (
            old_sid_to_x,
            old_x_to_sid,
            old_sid_to_tr,
            max_old_index_sid,
            corpus_present,
        ) = read_old_corpus(out_dir)
    except OldCorpusError as e:
        print(f"ERROR: {e}", file=sys.stderr)
        return 1
    if corpus_present and old_x_to_sid:
        print(
            f"carry-over: old index max sid {max_old_index_sid}, "
            f"referenced rows {len(old_sid_to_x)}, "
            f"unique x {len(old_x_to_sid)}",
            flush=True,
        )
    elif corpus_present:
        print(
            "WARN: a previous corpus is present but carries nothing (no "
            "index refs); using compact ids — audio keys and chunk "
            "translations will NOT be carried",
            file=sys.stderr,
            flush=True,
        )
    else:
        print(
            "WARN: no previous corpus present; using compact ids — audio "
            "keys and chunk translations will NOT be carried",
            file=sys.stderr,
            flush=True,
        )

    used_sids = sorted({ref["sid"] for v in sel.values() for ref in v})

    sid_map, carry_stats = build_sid_map(
        sentences, used_sids, old_x_to_sid, max_old_index_sid
    )
    print(
        f"carry-over: carried {carry_stats['carried']}, "
        f"new {carry_stats['new']}, "
        f"max id now {max(sid_map.values()) if sid_map else 0}",
        flush=True,
    )

    out_sentences = build_out_rows(
        sentences, used_sids, sid_map, old_x_to_sid, old_sid_to_tr
    )

    out_words = {
        w: {
            "refs": [[sid_map[r["sid"]], r["start"], r["end"]] for r in sel[w]],
        }
        for w in sorted(sel)
    }

    # wipe old chunks AFTER reading them for carry-over
    for old in out_dir.glob("data/s*.json"):
        old.unlink()

    # write chunks by id RANGE so gaps do not eat files
    chunks_map: dict[int, list[dict]] = {}
    for row in out_sentences:
        chunks_map.setdefault(row["i"] // CHUNK_SIZE, []).append(row)
    for cn in sorted(chunks_map):
        chunks_map[cn].sort(key=lambda r: r["i"])
        p = out_dir / "data" / f"s{cn:04d}.json"
        p.write_text(
            json.dumps(chunks_map[cn], ensure_ascii=False, separators=(",", ":")),
            encoding="utf-8",
        )

    index = {"v": 1, "h": "", "words": out_words, "s": len(out_sentences)}
    index["h"] = index_self_hash(index)
    (out_dir / "index.json").write_text(
        json.dumps(index, ensure_ascii=False, sort_keys=True, separators=(",", ":")),
        encoding="utf-8",
    )

    # cache matches for the translation pipeline (ids aligned with chunks)
    cache_sel = {}
    for w in sorted(sel):
        cache_sel[w] = [
            {"sid": sid_map[r["sid"]], "start": r["start"], "end": r["end"]}
            for r in sel[w]
        ]
    (WORK / "examples_matches.json").write_text(
        json.dumps(cache_sel, ensure_ascii=False),
        encoding="utf-8",
    )

    n_chunks = len(chunks_map)
    size_kb = sum(p.stat().st_size for p in (out_dir / "data").glob("*.json")) // 1024
    print(
        f"written: index.json + {n_chunks} chunks ({size_kb} KB), "
        f"{len(out_sentences)} sentences",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
