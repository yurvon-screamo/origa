"""Unit tests for ``build_examples.py`` example-selection fixes.

Covers the two content-side corrections of the wrong-furigana spike
(20261109082311-9i1um6f): junk Tanaka id readings never become ruby pairs,
and kanji words are only backed by sentences where the word actually
surfaces (an offset-less kana-variant match — the auxiliary てしまう usage
of 仕舞う — does not demonstrate the card word).
"""

from __future__ import annotations

import json

import pytest

import build_examples as gen
import examples_corpus_source as source
import examples_carry_over as carry
import examples_old_corpus as old_corpus
from _bline_tokens import bline_ruby


def test_bline_ruby_drops_numeric_id_readings():
    line = "彼(かれ) で(2028980) 法(ほう) て(2654270)"
    assert bline_ruby(line) == [["彼", "かれ"], ["法", "ほう"]]


def test_bline_ruby_keeps_all_kana_readings():
    line = "頭(あたま) を(を) 冷やせ(ひやせ)"
    assert bline_ruby(line) == [
        ["頭", "あたま"],
        ["を", "を"],
        ["冷やせ", "ひやせ"],
    ]


def _sentences(n):
    return [{"id": i, "x": f"sentence {i}", "en": "", "f": []} for i in range(n)]


def test_select_for_words_kanji_word_needs_surfaced_offset():
    # Arrange: both matches are offset-less (kana-variant auxiliary usage).
    sentences = _sentences(2)
    matches = {"仕舞う": {0: [-1, -1], 1: [-1, -1]}}

    # Act
    sel = gen.select_for_words(sentences, matches, {"仕舞う": "N4"})

    # Assert: no example is better than an example without the word.
    assert sel == {}


def test_select_for_words_kanji_word_drops_only_offsetless_refs():
    # Arrange: one surfacing match, one kana-variant match.
    sentences = _sentences(2)
    matches = {"頭": {0: [-1, -1], 1: [0, 1]}}

    # Act
    sel = gen.select_for_words(sentences, matches, {"頭": "N4"})

    # Assert
    assert sel == {"頭": [{"sid": 1, "start": 0, "end": 1}]}


def test_select_for_words_kana_word_keeps_offsetless_matches():
    # A kana word matched through its kanji spelling (朝 for あさ) is a
    # legitimate example: offsets stay [-1,-1] by design there.
    sentences = _sentences(1)
    matches = {"あさ": {0: [-1, -1]}}

    sel = gen.select_for_words(sentences, matches, {"あさ": "N5"})

    assert sel == {"あさ": [{"sid": 0, "start": -1, "end": -1}]}


# ---------------------------------------------------------------------------
# Carry-over of stable sentence ids (post-#929 regeneration)
# ---------------------------------------------------------------------------


def _make_old_corpus(tmp_path, rows, refs):
    """Build a minimal previous corpus in tmp_path/cdn-style layout."""
    data_dir = tmp_path / "data"
    data_dir.mkdir(parents=True, exist_ok=True)
    # chunk by id range (1000 per chunk) like the real writer
    chunks: dict[int, list[dict]] = {}
    for r in rows:
        chunks.setdefault(r["i"] // 1000, []).append(r)
    for cn, part in chunks.items():
        part.sort(key=lambda r: r["i"])
        (data_dir / f"s{cn:04d}.json").write_text(
            json.dumps(part, ensure_ascii=False, separators=(",", ":")),
            encoding="utf-8",
        )
    index = {"v": 1, "h": "h", "words": {}, "s": len(rows)}
    # build words -> refs
    words_map: dict[str, list] = {}
    for sid, word in refs.items():
        words_map.setdefault(word, []).append([sid, 0, 1])
    for w, rs in words_map.items():
        index["words"][w] = {"refs": rs}
    (tmp_path / "index.json").write_text(
        json.dumps(index, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    return tmp_path


def test_read_old_corpus_empty_when_no_previous(tmp_path):
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert sid_to_x == {} and x_to_sid == {} and sid_to_tr == {} and max_sid == 0


def test_read_old_corpus_drops_filler_rows(tmp_path):
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    rows = [
        {"i": 0, "x": "alpha", "en": "a", "f": [], "ru": "ра", "vi": "va", "ko": "ka"},
        {
            "i": 23000,
            "x": "filler text",
            "en": "",
            "f": [],
            "w": "word",
            "ru": "рф",
            "vi": "вф",
            "ko": "кф",
        },
    ]
    # only sid 0 is referenced
    _make_old_corpus(out_dir, rows, {0: "w"})
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert 0 in sid_to_x
    assert 23000 not in sid_to_x
    assert "filler text" not in x_to_sid
    assert max_sid == 0


def test_read_old_corpus_carries_translations(tmp_path):
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    rows = [
        {
            "i": 5,
            "x": "hello",
            "en": "hi",
            "f": [],
            "ru": "привет",
            "vi": "xin",
            "ko": "안",
        },
    ]
    _make_old_corpus(out_dir, rows, {5: "w"})
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert sid_to_x[5] == "hello"
    assert x_to_sid["hello"] == 5
    assert sid_to_tr[5] == {"ru": "привет", "vi": "xin", "ko": "안"}
    assert max_sid == 5


def test_read_old_corpus_collision_min_sid_wins(tmp_path):
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    rows = [
        {"i": 2, "x": "dup", "en": "", "f": [], "ru": "r2"},
        {"i": 7, "x": "dup", "en": "", "f": [], "ru": "r7"},
    ]
    _make_old_corpus(out_dir, rows, {2: "w", 7: "w2"})
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert x_to_sid["dup"] == 2  # min sid wins
    assert sid_to_x[2] == "dup" and sid_to_x[7] == "dup"
    assert max_sid == 7


def test_build_sid_map_carries_matching_and_new_above_max():
    sentences = [
        {"id": 0, "x": "old text", "en": "", "f": []},
        {"id": 1, "x": "brand new", "en": "", "f": []},
    ]
    used_sids = [0, 1]
    old_x_to_sid = {"old text": 42}
    sid_map, stats = carry.build_sid_map(sentences, used_sids, old_x_to_sid, 42)
    assert sid_map[0] == 42  # carried
    assert sid_map[1] > 42  # new above max
    assert stats == {"carried": 1, "new": 1}


def test_build_sid_map_duplicate_x_loser_gets_new_id():
    sentences = [
        {"id": 0, "x": "dup", "en": "", "f": []},
        {"id": 1, "x": "dup", "en": "", "f": []},
    ]
    used_sids = [0, 1]
    # only one old sid for "dup" -> second becomes new
    old_x_to_sid = {"dup": 10}
    sid_map, stats = carry.build_sid_map(sentences, used_sids, old_x_to_sid, 10)
    assert sid_map[0] == 10  # carried (first)
    assert sid_map[1] > 10  # loser -> new id
    assert stats["carried"] == 1 and stats["new"] == 1


def test_build_sid_map_no_old_corpus_uses_compact_ids():
    sentences = [
        {"id": 0, "x": "a", "en": "", "f": []},
        {"id": 1, "x": "b", "en": "", "f": []},
    ]
    used_sids = [0, 1]
    sid_map, stats = carry.build_sid_map(sentences, used_sids, {}, 0)
    assert sid_map == {0: 0, 1: 1}
    assert stats == {"carried": 0, "new": 2}


def test_read_old_corpus_empty_when_dir_absent(tmp_path):
    # fresh machine: no previous corpus at all -> legit compact fallback
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        tmp_path
    )
    assert sid_to_x == {} and x_to_sid == {} and sid_to_tr == {} and max_sid == 0


def test_read_old_corpus_raises_on_broken_index(tmp_path):
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    (out_dir / "index.json").write_text("{ not json", encoding="utf-8")
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_raises_on_broken_chunk(tmp_path):
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    (out_dir / "data" / "s0001.json").write_text("]{broken", encoding="utf-8")
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_raises_on_incomplete_corpus(tmp_path):
    # index references sids that no chunk row provides: unusable for carry
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    (out_dir / "index.json").write_text(
        json.dumps({"v": 1, "h": "", "words": {"w": {"refs": [[77, 0, 1]]}}, "s": 1}),
        encoding="utf-8",
    )
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_parse_old_chunk_row_drops_filler_and_malformed():
    referenced = {5}
    assert old_corpus.parse_old_chunk_row({"i": 5, "x": "ok"}, referenced) == (
        5,
        "ok",
        {},
    )
    assert (
        old_corpus.parse_old_chunk_row(
            {"i": 23000, "x": "filler", "w": "w"}, referenced
        )
        is None
    )
    assert old_corpus.parse_old_chunk_row({"i": "NaN", "x": "bad"}, referenced) is None
    assert old_corpus.parse_old_chunk_row({"x": "no id"}, referenced) is None
    assert old_corpus.parse_old_chunk_row("not a dict", referenced) is None
    assert old_corpus.parse_old_chunk_row({"i": 6, "x": ""}, referenced) is None


def test_build_out_rows_carries_translations():
    sentences = [{"id": 0, "x": "old text", "en": "e0", "f": [["旧", "きゅう"]]}]
    sid_map = {0: 42}
    old_x_to_sid = {"old text": 42}
    old_sid_to_tr = {42: {"ru": "ра", "vi": "va", "ko": "ko"}}
    rows = carry.build_out_rows(sentences, [0], sid_map, old_x_to_sid, old_sid_to_tr)
    assert rows == [
        {
            "i": 42,
            "x": "old text",
            "en": "e0",
            "f": [["旧", "きゅう"]],
            "ru": "ра",
            "vi": "va",
            "ko": "ko",
        }
    ]


def test_build_out_rows_new_row_ships_without_translations():
    sentences = [{"id": 0, "x": "brand new", "en": "e0", "f": []}]
    sid_map = {0: 22413}
    rows = carry.build_out_rows(sentences, [0], sid_map, {}, {})
    assert rows == [{"i": 22413, "x": "brand new", "en": "e0", "f": []}]


def test_read_old_corpus_raises_when_index_present_but_chunks_missing(tmp_path):
    # half-corpus: index references sentences, no chunk files at all
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    (out_dir / "index.json").write_text(
        json.dumps({"v": 1, "h": "", "words": {"w": {"refs": [[5, 0, 1]]}}, "s": 1}),
        encoding="utf-8",
    )
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_raises_when_chunks_present_but_index_missing(tmp_path):
    # half-corpus: chunk files exist, index.json gone
    out_dir = tmp_path / "examples"
    (out_dir / "data").mkdir(parents=True)
    (out_dir / "data" / "s0000.json").write_text(
        json.dumps([{"i": 5, "x": "hello", "en": "hi", "f": []}]),
        encoding="utf-8",
    )
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_raises_on_semantically_broken_index(tmp_path):
    # words: null -> OldCorpusError with instructions, not a raw AttributeError
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    (out_dir / "index.json").write_text(
        json.dumps({"v": 1, "h": "", "words": None, "s": 1}),
        encoding="utf-8",
    )
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_present_but_empty_corpus_is_quiet_degenerate(tmp_path):
    # a present corpus with zero refs carries nothing: honest empty result
    out_dir = tmp_path / "examples"
    out_dir.mkdir()
    (out_dir / "index.json").write_text(
        json.dumps({"v": 1, "h": "", "words": {}, "s": 0}),
        encoding="utf-8",
    )
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert (sid_to_x, x_to_sid, sid_to_tr, max_sid) == ({}, {}, {}, 0)
    assert present is True


def test_read_old_corpus_raises_on_malformed_ref_element(tmp_path):
    # a non-numeric sid inside an otherwise-valid index is corruption, not leniency
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    (out_dir / "index.json").write_text(
        json.dumps({"v": 1, "h": "", "words": {"w": {"refs": [["x", 0, 1]]}}, "s": 1}),
        encoding="utf-8",
    )
    with pytest.raises(old_corpus.OldCorpusError):
        old_corpus.read_old_corpus(out_dir)


def test_read_old_corpus_tolerates_empty_ref_lists(tmp_path):
    # an empty refs array = word without examples: legitimate, not corruption
    out_dir = _make_old_corpus(
        tmp_path / "examples",
        [{"i": 5, "x": "hello", "en": "hi", "f": []}],
        {5: "w"},
    )
    index = json.loads((out_dir / "index.json").read_text(encoding="utf-8"))
    index["words"]["no-examples-word"] = {"refs": []}
    (out_dir / "index.json").write_text(json.dumps(index), encoding="utf-8")
    sid_to_x, x_to_sid, sid_to_tr, max_sid, present = old_corpus.read_old_corpus(
        out_dir
    )
    assert present is True and x_to_sid == {"hello": 5} and max_sid == 5


# ---------------------------------------------------------------------------
# Token-boundary filter for the substring pass (uwuwu#1792)
# ---------------------------------------------------------------------------


@pytest.fixture
def furigana(monkeypatch):
    # Deterministic dictionary: no CDN dependency, only the pair used below.
    monkeypatch.setattr(
        source, "load_furigana", lambda: ({"書く": {"かく"}}, {"かく": {"書く"}})
    )


def _parse(tmp_path, pairs, words):
    lines: list[str] = []
    for ja, bline in pairs:
        lines.append(f"A: {ja}\ttranslation")
        lines.append(f"B: {bline}")
    path = tmp_path / "examples.utf"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return gen.parse_and_match(words, path)


@pytest.mark.parametrize(
    ("word", "ja", "bline"),
    [
        (
            "セーフ",
            "セーフティーボックスを利用したい。",
            "セーフティーボックス(セーフティーボックス) を(を) 利用(利用)し(する)たい(たい) 。",
        ),
        (
            "タイル",
            "彼はスタイルがいい。",
            "彼(かれ)[01] は スタイル[01] が(#2028930) いい",
        ),
        (
            "れんぼ",
            "かくれんぼをした。",
            "かくれんぼ(かくれんぼ) を(を) し(する)た(た) 。",
        ),
        (
            "ノー",
            "彼はノートに書き留めた。",
            "彼(彼) は(は) ノート(ノート) に(に) 書き留め(書き留める)た(た) 。",
        ),
    ],
)
def test_substring_inside_a_longer_token_is_not_registered(
    tmp_path, furigana, word, ja, bline
):
    # Arrange
    pairs = [(ja, bline)]

    # Act
    _, matches = _parse(tmp_path, pairs, {word: "N3"})

    # Assert: the raw find() hit is inside a different token — no ref, no example.
    assert matches.get(word, {}) == {}


def test_token_surface_after_base_fallback_keeps_compound_word(tmp_path, furigana):
    # Arrange: the base 此れ is absent from the A-line; the braced surface これ is present.
    pairs = [
        (
            "彼はこれ以上歩けない。",
            "彼(かれ)[01] は 此れ[01]{これ} 以上 歩く{歩けない} 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"これ以上": "N3"})

    # Assert
    assert matches["これ以上"] == {0: [2, 6]}


def test_braced_surfaces_keep_inflected_phrase(tmp_path, furigana):
    # Arrange: both token bases (待つ, 下さい) differ from their surfaces.
    pairs = [
        (
            "彼が帰ってくるときまでお待ちください。",
            "彼(かれ) が(#2028930) 帰る{帰って} 来る(くる)[01]{くる} 時(とき){とき} "
            + "迄{まで} 待つ{お待ち} 下さい{ください} 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"お待ちください": "N3"})

    # Assert
    assert matches["お待ちください"] == {0: [11, 18]}


def test_token_with_tilde_suffix_keeps_whole_word(tmp_path, furigana):
    # Arrange
    pairs = [
        (
            "私は、アイスコーヒーが好きではないし、彼女もそうだ。",
            "私(わたし)[01] は アイスコーヒー~ が(#2028930) 好き(すき) では無い{ではない} "
            + "為る(する){し} 彼女 も 然う[01]{そう} だ 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"アイスコーヒー": "N3"})

    # Assert
    assert matches["アイスコーヒー"] == {0: [3, 10]}


def test_kana_word_matched_by_kanji_form_keeps_offsetless_ref(tmp_path, furigana):
    # Arrange: かく is the reading of the surfaced token 書く.
    pairs = [("彼は本を書く。", "彼(彼) は(は) 本(本) を(を) 書く(かく) 。")]

    # Act
    _, matches = _parse(tmp_path, pairs, {"かく": "N5", "書く": "N5"})

    # Assert
    assert matches["かく"] == {0: [-1, -1]}
    assert matches["書く"] == {0: [4, 6]}


def test_candidate_outside_all_token_spans_is_not_registered(tmp_path, furigana):
    # Arrange: the Tanaka B-line skips the proper name entirely (uwuwu#1792 variant 1).
    pairs = [
        (
            "ウォルターはジョンのひどい侮辱に面食らった。",
            "は の 酷い(ひどい){ひどい} 侮辱 に 面食らう{面食らった}~ 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"ウォルター": "N3"})

    # Assert: the accepted cost of variant 1 — the name loses its example.
    assert matches.get("ウォルター", {}) == {}


def test_prefix_of_longer_token_is_not_registered(tmp_path, furigana):
    # Arrange: お好み焼き is a substring of the token お好み焼き屋 (accepted loss).
    pairs = [
        (
            "お好み焼き屋に行ったので、なんか服が油臭い！",
            "お好み焼き屋~ に 行く[01]{行った} ので なんか 服(ふく)[01] "
            + "が(#2028930) 油 臭い(くさい)[04] 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"お好み焼き": "N3"})

    # Assert
    assert matches.get("お好み焼き", {}) == {}


def test_token_surface_keeps_cicada_word_and_rejects_seminar_substring(
    tmp_path, furigana
):
    # Arrange: a real Tanaka B-line carries セミ in braces; セミナー is a different token.
    pairs = [
        ("セミが鳴いている。", "蝉{セミ} が(#2028930) 鳴く[01]{鳴いている}"),
        (
            "今日のセミナーに行った。",
            "今日(今日) の(の) セミナー(セミナー) に(に) 行っ(行く)た(た) 。",
        ),
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"セミ": "N5", "セミナー": "N4"})

    # Assert
    assert matches["セミ"] == {0: [0, 2]}
    assert matches["セミナー"] == {1: [3, 7]}


def test_tilde_token_keeps_new_year_word(tmp_path, furigana):
    # Arrange: お年玉 appears only as a non-headword token surface.
    pairs = [
        (
            "それはいわゆる「お年玉」でした。",
            "其れ[01]{それ} は 所謂{いわゆる} お年玉~ です{でした}",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"お年玉": "N4"})

    # Assert
    assert matches["お年玉"] == {0: [8, 11]}


def test_token_search_retries_from_zero_for_an_out_of_order_bline():
    # Arrange: 本 precedes 彼 in the B-line, so the second token needs a retry.
    from _bline_tokens import bline_token_spans

    # Act
    spans = bline_token_spans(
        "彼は本を書く。", "本(本) 彼(かれ) は(は) を(を) 書く(かく) 。"
    )

    # Assert: the cursor moves back to the earlier token and continues from there.
    assert spans[0] == (2, 3)
    assert spans[1] == (0, 1)


def test_sentence_ids_stay_aligned_when_a_bline_is_missing(tmp_path, furigana):
    # Arrange: a valid A-line in the middle has no following B-line.
    path = tmp_path / "examples.utf"
    path.write_text(
        "A: セミが鳴いている。\te\nB: 蝉{セミ} が(#2028930) 鳴く[01]{鳴いている}\n"
        "A: 彼は本を書く。\te\n"
        "A: 彼はスタイルがいい。\te\nB: 彼(かれ)[01] は スタイル[01] が(#2028930) いい\n",
        encoding="utf-8",
    )

    # Act
    sentences, matches = gen.parse_and_match({"セミ": "N5", "スタイル": "N3"}, path)

    # Assert: sentences[sid] is the A-line with that id, and refs point at it.
    assert [s["id"] for s in sentences] == [0, 1, 2]
    assert [s["x"] for s in sentences] == [
        "セミが鳴いている。",
        "彼は本を書く。",
        "彼はスタイルがいい。",
    ]
    assert matches["セミ"] == {0: [0, 2]}
    assert matches["スタイル"] == {2: [2, 6]}


def test_token_search_order_does_not_admit_a_prefix_of_a_later_token(
    tmp_path, furigana
):
    # Arrange: 事(こと) is located after 軍事上; a per-surface retry from zero
    # would move the cursor backwards and admit 軍事 as a token prefix.
    pairs = [
        (
            "原子力を軍事上の目的に使用することは許されない。",
            "原子力 を 軍事上{軍事上の} 目的 に 使用 為る(する){する} "
            + "事(こと){こと} に 許す{許されない} 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"軍事": "N3"})

    # Assert
    assert matches.get("軍事", {}) == {}


def test_cross_token_substring_is_not_registered(tmp_path, furigana):
    # Arrange: 中立 crosses the 途中 / 立ち寄った token boundary.
    pairs = [
        (
            "彼はロサンゼルスとシカゴに途中立ち寄った。",
            "彼(かれ)[01] は ロサンゼルス と シカゴ に 途中 立ち寄る{立ち寄った} 。",
        )
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"中立": "N3"})

    # Assert
    assert matches.get("中立", {}) == {}


# ---------------------------------------------------------------------------
# Reading collisions in the index path (uwuwu#1999)
# ---------------------------------------------------------------------------


@pytest.fixture
def reading_collision_furigana(monkeypatch):
    # 値 and 寝 share the reading ね; the B-line below also carries 値段.
    monkeypatch.setattr(
        source,
        "load_furigana",
        lambda: ({"値": {"ね"}, "寝": {"ね"}}, {"ね": {"値", "寝"}}),
    )


def test_index_hit_on_misaligned_reading_loses_positive_offset(
    tmp_path, reading_collision_furigana
):
    # Arrange: the ね reading of the 寝 token hits 値, whose surface occurs
    # inside the 値段 token — the raw find() span [0,1) is not token-aligned.
    pairs = [("値段を見て寝た。", "値段(ねだん) を 見(み) て 寝(ね) た")]

    # Act
    _, matches = _parse(tmp_path, pairs, {"値": "N4", "寝": "N5"})

    # Assert: no offset points at a token that does not carry this word.
    assert matches["値"][0] == [-1, -1]


def test_index_hit_on_aligned_surface_keeps_positive_offset(tmp_path, furigana):
    # Arrange: 値 is hit by its own surfaced form (the reading is irrelevant).
    pairs = [("値が上がった。", "値(ね) が 上がっ(あがっ) た")]

    # Act
    _, matches = _parse(tmp_path, pairs, {"値": "N4"})

    # Assert: an aligned surface keeps a positive offset.
    assert matches["値"][0] == [0, 1]


@pytest.mark.parametrize(
    ("word", "ja", "bline", "offset"),
    [
        (
            "一段と",
            "ゲームで一段と盛り上がった。",
            "ゲーム で(#2028980) 一段(いちだん)[01]{一段と} 盛り上がる[02]{盛り上がった}",
            [4, 7],
        ),
        (
            "主な",
            "彼はその計画の主な目的を説明した。",
            "彼(かれ)[01] は 其の[01]{その} 計画 の 主(おも){主な} 目的 を 説明 為る(する){した}",
            [7, 9],
        ),
        (
            "小包み",
            "彼女は難民のために古着の小包みを送った。",
            "彼女[01] は 難民 の 為に{ために} 古着 の 小包{小包み} を 送る{送った}",
            [12, 15],
        ),
        (
            "身体",
            "彼は非常に身体が弱くて力仕事はできなかった。",
            "彼(かれ)[01] は 非常に 体(からだ){身体} が(#2028930) 弱い{弱くて} "
            + "力仕事~ は 出来る{できなかった}",
            [5, 7],
        ),
        (
            "コンピューター",
            "彼は新しいコンピューターを買ったらしい。",
            "彼(かれ)[01] は 新しい コンピュータ{コンピューター} を 買う[01]{買った} らしい",
            [5, 12],
        ),
        (
            "一段",
            "ゲームで一段と盛り上がった。",
            "ゲーム で(#2028980) 一段(いちだん)[01]{一段と} 盛り上がる[02]{盛り上がった}",
            [4, 6],
        ),
        (
            "エスカレーター",
            "上りのエスカレーターはどこですか？",
            "上り[01]{上りの} エスカレーター{エスカレータ}~ は 何処{どこ} ですか",
            [3, 10],
        ),
        (
            "にも",
            "申込書は全ページにもれなく記入する必要がある。",
            "申込書 は 全 頁(ページ)[01]{ページ} にも{に} 漏れなく{もれなく}~ "
            + "記入 為る(する){する} 必要[02] が(#2028930)[01] 有る{ある}",
            [8, 10],
        ),
    ],
)
def test_braced_surface_token_keeps_its_full_span(
    tmp_path, furigana, word, ja, bline, offset
):
    # Arrange: the dictionary base is a substring of the actual braced surface
    # (or occurs elsewhere in the sentence); its span must not truncate the word.
    # Act
    _, matches = _parse(tmp_path, [(ja, bline)], {word: "N4"})

    # Assert: the full surface is token-aligned and keeps its example offset.
    assert matches[word][0] == offset


# ---------------------------------------------------------------------------
# Offset-less hits keep the word in `holes` (uwuwu#2121)
# ---------------------------------------------------------------------------


@pytest.fixture
def compound_collision_furigana(monkeypatch):
    # An artificial shared reading makes これ以上 an index hit without its
    # surface: the word gets [-1,-1] and must stay searchable in later lines.
    monkeypatch.setattr(
        source,
        "load_furigana",
        lambda: (
            {"これ以上": {"これいじょう"}, "寝": {"これいじょう"}},
            {"これいじょう": {"これ以上", "寝"}},
        ),
    )


def test_offsetless_index_hit_stays_in_holes_for_a_later_aligned_sentence(
    tmp_path, compound_collision_furigana
):
    # Arrange: line 0 hits これ以上 by reading only; line 1 surfaces it across
    # two B-line tokens (so the substring pass is the only path to the ref).
    pairs = [
        ("値段を見て寝た。", "値段(ねだん) を 見(み) て 寝(これいじょう) た"),
        (
            "彼はこれ以上歩けない。",
            "彼(かれ)[01] は 此れ[01]{これ} 以上 歩く{歩けない} 。",
        ),
    ]

    # Act
    _, matches = _parse(tmp_path, pairs, {"これ以上": "N3"})

    # Assert: the offset-less hit does not close the word to the second line.
    assert matches["これ以上"] == {0: [-1, -1], 1: [2, 6]}


def test_substring_pass_ignores_a_misaligned_first_occurrence(tmp_path, furigana):
    # Arrange: the first これ以上 sits inside the token これ以上は; the second
    # one spans the aligned tokens 此れ{これ} + 以上.
    ja = "これ以上は言えない。彼はこれ以上歩けない。"
    bline = (
        "これ以上は~ 言う{言えない} 。 彼(かれ) は 此れ[01]{これ} "
        "以上 歩く{歩けない} 。"
    )

    # Act
    _, matches = _parse(tmp_path, [(ja, bline)], {"これ以上": "N3"})

    # Assert: the aligned occurrence wins over the earlier misaligned one.
    assert matches["これ以上"] == {0: [12, 16]}


def test_index_hit_ignores_a_misaligned_first_occurrence(
    tmp_path, reading_collision_furigana
):
    # Arrange: the first 値 is inside the 値段 token; the second one is its own
    # surfaced token and carries the ね reading that produces the index hit.
    ja = "値段を見て値が上がった。"
    bline = "値段(ねだん) を 見(み) て 値(ね) が 上がっ(あがっ) た"

    # Act
    _, matches = _parse(tmp_path, [(ja, bline)], {"値": "N4"})

    # Assert: an aligned occurrence exists, so no offset-less ref is written.
    assert matches["値"] == {0: [5, 6]}
