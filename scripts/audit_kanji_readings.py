#!/usr/bin/env python3
"""Kanji readings audit: remove dead readings, fix popular_words, ensure chunk coverage.

Run it, read the report, then re-run with --apply. The audit itself:

1. index the readings JmdictFurigana demonstrates per kanji ("alive");
2. drop on/kun readings no alive reading matches;
3. keep only popular words that exist in the chunks with a Russian
   translation and sit in a JLPT list;
4. for every surviving reading, keep or add a JLPT word demonstrating
   it; readings no JLPT word demonstrates are dropped;
5. never leave a kanji with zero readings or zero popular words when
   the corpus offers any.

Parsing lives in furigana_spans, matching predicates in
kanji_reading_coverage, popular-word selection in kanji_popular_words; this entry loads the corpus, audits
one kanji entry at a time, and writes the report.
"""

import argparse
import glob
import json
from collections.abc import Callable
from pathlib import Path

from _cdn_corpus import corpus_dir
from furigana_spans import build_alive_readings, build_furigana_lookup
from kanji_reading_coverage import (
    kata_to_hira,
    reading_matches_kun,
    reading_matches_on,
)
from kanji_popular_words import (
    ReadingKind,
    candidate_pool,
    covered_reading_indexes,
    fallback_popular_word,
    fill_popular_slots,
    pick_covering_words,
    valid_popular_words,
)

ROOT = Path(__file__).resolve().parent.parent
KANJI_PATH = corpus_dir() / "dictionary" / "kanji.json"
FURIGANA_PATH = corpus_dir() / "dictionaries" / "JmdictFurigana.txt"
CHUNK_GLOB = str(corpus_dir() / "dictionary" / "chunk_*.json")
JLPT_GLOB = str(corpus_dir() / "well_known_set" / "jlpt_n*.json")
REPORT_PATH = ROOT / "scripts" / "kanji_audit_changes.json"


def load_chunks() -> dict[str, dict]:
    """Load all chunk files → { word: { english_translation, russian_translation } }."""
    chunks: dict[str, dict] = {}
    for f in sorted(glob.glob(CHUNK_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        for word, entry in data.items():
            chunks[word] = entry
    return chunks


def load_jlpt_lists() -> dict[str, list[str]]:
    """Load JLPT lists → { 'N5': [words...], ... }."""
    jlpt: dict[str, list[str]] = {}
    for f in sorted(glob.glob(JLPT_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        level = data.get("level", "")
        words = data.get("words", [])
        if level and words:
            jlpt[level] = words
    return jlpt


def load_jlpt_word_set() -> set[str]:
    """Load all JLPT words into a single set for fast membership testing."""
    words: set[str] = set()
    for f in sorted(glob.glob(JLPT_GLOB)):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        words.update(data.get("words", []))
    return words


def prune_dead_readings(
    readings: list[str],
    rtype: str,
    alive_set: set[str],
    matcher: Callable[[str, set[str]], bool],
    kanji: str,
    removed_detail: list[dict],
) -> tuple[list[str], list[dict]]:
    """Readings an alive reading matches; the rest is reported dead.

    Matching is done in hiragana for ON readings (the stored form is
    katakana); KUN readings compare as stored.
    """
    kept: list[str] = []
    removed: list[dict] = []
    for r in readings:
        compared = kata_to_hira(r) if rtype == "on" else r
        if alive_set and matcher(compared, alive_set):
            kept.append(r)
        else:
            removed.append({"reading": r, "type": rtype})
            removed_detail.append(
                {
                    "kanji": kanji,
                    "reading": r,
                    "type": rtype,
                    "reason": "dead_in_jmdict",
                }
            )
    return kept, removed


def drop_uncovered_readings(
    new_on: list[str],
    new_kun: list[str],
    readings: list[ReadingKind],
    covered: set[int],
    kanji: str,
    removed_detail: list[dict],
) -> tuple[list[dict], int, int]:
    """Remove the readings no kept or added word demonstrates.

    Returns the removal records and the per-kind counts.
    """
    removed: list[dict] = []
    removed_on = 0
    removed_kun = 0
    for idx, (reading, rtype) in enumerate(readings):
        if idx in covered:
            continue
        if rtype == "on":
            new_on.remove(reading)
            removed_on += 1
        else:
            new_kun.remove(reading)
            removed_kun += 1
        removed.append({"reading": reading, "type": rtype})
        removed_detail.append(
            {
                "kanji": kanji,
                "reading": reading,
                "type": rtype,
                "reason": "no_jlpt_covering_word",
            }
        )
    return removed, removed_on, removed_kun


class AuditInputs:
    """Corpus indexes one kanji entry is audited against."""

    def __init__(
        self, alive_readings, chunks, jlpt_lists, jlpt_word_set, furigana_lookup
    ):
        self.alive_readings = alive_readings
        self.chunks = chunks
        self.jlpt_lists = jlpt_lists
        self.jlpt_word_set = jlpt_word_set
        self.furigana_lookup = furigana_lookup


def audit_one_kanji(entry: dict, inputs: AuditInputs, removed_detail: list[dict]):
    """Audit one kanji entry; returns (new entry, change record, counters).

    The change record is None when the entry survives untouched.
    Counters: readings_removed_on/kun, words_removed, words_added.
    """
    kanji = entry["kanji"]
    jlpt = entry["jlpt"]
    alive_set = inputs.alive_readings.get(kanji, set())

    new_on, removed_on_records = prune_dead_readings(
        entry["on_readings"], "on", alive_set, reading_matches_on, kanji, removed_detail
    )
    new_kun, removed_kun_records = prune_dead_readings(
        entry["kun_readings"],
        "kun",
        alive_set,
        reading_matches_kun,
        kanji,
        removed_detail,
    )
    # Backup alive readings for the safety net below.
    alive_on_backup = list(new_on)
    alive_kun_backup = list(new_kun)

    new_popular, words_removed = valid_popular_words(
        entry.get("popular_words", []), inputs.chunks, inputs.jlpt_word_set
    )

    readings: list[ReadingKind] = [(r, "on") for r in new_on] + [
        (r, "kun") for r in new_kun
    ]
    covered = covered_reading_indexes(
        readings, kanji, new_popular, inputs.furigana_lookup
    )
    uncovered_indexes = [i for i in range(len(readings)) if i not in covered]
    candidates = candidate_pool(
        kanji, jlpt, inputs.chunks, inputs.jlpt_lists, new_popular
    )
    words_added, picked = pick_covering_words(
        readings,
        uncovered_indexes,
        kanji,
        candidates,
        new_popular,
        inputs.furigana_lookup,
    )
    covered |= picked

    # Readings in `readings` are the pre-drop list; indexes still align
    # because drop_uncovered_readings walks the same list.
    removed_records, removed_on_extra, removed_kun_extra = drop_uncovered_readings(
        new_on, new_kun, readings, covered, kanji, removed_detail
    )

    restored = None
    if not new_on and not new_kun and (alive_on_backup or alive_kun_backup):
        new_on = alive_on_backup
        new_kun = alive_kun_backup
        restored = len(new_on) + len(new_kun)

    added_fill = fill_popular_slots(
        new_popular, candidates, max(len(new_on) + len(new_kun), 1)
    )
    words_added = words_added + added_fill

    if not new_popular:
        fallback = fallback_popular_word(kanji, inputs.chunks)
        if fallback:
            new_popular.append(fallback)
            words_added.append(fallback)

    new_entry = dict(entry)
    new_entry["on_readings"] = new_on
    new_entry["kun_readings"] = new_kun
    new_entry["popular_words"] = new_popular

    counters = {
        "on_removed": len(removed_on_records) + removed_on_extra,
        "kun_removed": len(removed_kun_records) + removed_kun_extra,
        "words_removed": len(words_removed),
        "words_added": len(words_added),
    }
    modified = (
        new_on != entry["on_readings"]
        or new_kun != entry["kun_readings"]
        or new_popular != entry.get("popular_words", [])
    )
    if not modified:
        return new_entry, None, counters

    change: dict = {
        "jlpt": jlpt,
        "readings_removed": removed_on_records + removed_kun_records + removed_records,
        "words_removed": words_removed,
        "words_added": words_added,
        "final_on_readings": new_on,
        "final_kun_readings": new_kun,
        "final_popular_words": new_popular,
    }
    if restored is not None:
        change["readings_restored"] = restored
    return new_entry, change, counters


def load_audit_inputs() -> AuditInputs:
    print("Phase 1: Building alive-readings index from JmdictFurigana...")
    alive_readings = build_alive_readings(FURIGANA_PATH)
    print(f"  Kanji chars with alive readings: {len(alive_readings)}")

    print("Phase 1b: Building furigana lookup for reading-coverage matching...")
    furigana_lookup = build_furigana_lookup(FURIGANA_PATH)
    print(f"  Words in furigana lookup: {len(furigana_lookup)}")

    print("Loading chunk files...")
    chunks = load_chunks()
    print(f"  Total chunk entries: {len(chunks)}")

    print("Loading JLPT word lists...")
    jlpt_lists = load_jlpt_lists()
    for lvl, words in sorted(jlpt_lists.items()):
        print(f"  {lvl}: {len(words)} words")

    jlpt_word_set = load_jlpt_word_set()
    print(f"  Total JLPT words: {len(jlpt_word_set)}")

    return AuditInputs(
        alive_readings, chunks, jlpt_lists, jlpt_word_set, furigana_lookup
    )


def audit_summary(
    new_kanji_list: list[dict], chunks: dict[str, dict], counters: dict
) -> dict:
    kanji_with_empty_pw = sum(1 for k in new_kanji_list if not k.get("popular_words"))
    pw_in_chunks = sum(
        1
        for k in new_kanji_list
        for w in k.get("popular_words", [])
        if w in chunks and chunks[w].get("russian_translation", "").strip()
    )
    total_pw = sum(len(k.get("popular_words", [])) for k in new_kanji_list)
    coverage = (pw_in_chunks / total_pw * 100) if total_pw > 0 else 0
    return {
        "total_kanji": len(new_kanji_list),
        "kanji_modified": counters["kanji_modified"],
        "readings_removed": counters["on_removed"] + counters["kun_removed"],
        "on_readings_removed": counters["on_removed"],
        "kun_readings_removed": counters["kun_removed"],
        "popular_words_removed": counters["words_removed"],
        "popular_words_added": counters["words_added"],
        "kanji_with_empty_popular_words_after": kanji_with_empty_pw,
        "coverage_percent": round(coverage, 2),
    }


def print_summary(summary: dict) -> None:
    print()
    print("=" * 60)
    print("AUDIT SUMMARY")
    print("=" * 60)
    print(f"  Total kanji:          {summary['total_kanji']}")
    print(f"  Kanji modified:       {summary['kanji_modified']}")
    print(f"  ON readings removed:  {summary['on_readings_removed']}")
    print(f"  KUN readings removed: {summary['kun_readings_removed']}")
    print(f"  Total readings removed: {summary['readings_removed']}")
    print(f"  Popular words removed: {summary['popular_words_removed']}")
    print(f"  Popular words added:   {summary['popular_words_added']}")
    print(f"  Empty popular_words:   {summary['kanji_with_empty_popular_words_after']}")
    print(f"  Coverage:              {summary['coverage_percent']}%")
    print()


def write_removed_words(changes_by_kanji: dict[str, dict]) -> tuple[Path, int]:
    # The companion creation guard reads the Rust constant
    # origa/src/dictionary/removed_popular_words.rs — sync it manually
    # after an audit run; see the constant's MAINTENANCE note.
    removed_words = sorted(
        set(w for ch in changes_by_kanji.values() for w in ch["words_removed"])
    )
    removed_words_path = ROOT / "scripts" / "removed_popular_words.json"
    with open(removed_words_path, "w", encoding="utf-8") as f:
        json.dump(removed_words, f, ensure_ascii=False, indent=2)
    return removed_words_path, len(removed_words)


def main():
    parser = argparse.ArgumentParser(description="Kanji readings audit")
    parser.add_argument(
        "--apply", action="store_true", help="Apply changes to kanji.json"
    )
    args = parser.parse_args()

    print("=== Kanji Readings Audit ===")
    print(f"Mode: {'APPLY' if args.apply else 'DRY-RUN'}")
    print()

    inputs = load_audit_inputs()

    print()
    print("Phase 2: Loading kanji.json...")
    with open(KANJI_PATH, "r", encoding="utf-8") as f:
        kanji_data = json.load(f)
    kanji_list = kanji_data["kanji"]
    print(f"  Total kanji: {len(kanji_list)}")

    removed_readings_detail: list[dict] = []
    changes_by_kanji: dict[str, dict] = {}
    totals = {
        "on_removed": 0,
        "kun_removed": 0,
        "words_removed": 0,
        "words_added": 0,
        "kanji_modified": 0,
    }
    new_kanji_list = []
    for entry in kanji_list:
        new_entry, change, counters = audit_one_kanji(
            entry, inputs, removed_readings_detail
        )
        new_kanji_list.append(new_entry)
        for key in totals:
            if key != "kanji_modified":
                totals[key] += counters[key]
        if change is not None:
            totals["kanji_modified"] += 1
            changes_by_kanji[entry["kanji"]] = change

    summary = audit_summary(new_kanji_list, inputs.chunks, totals)
    print_summary(summary)

    if not args.apply:
        print("DRY-RUN: No changes applied to kanji.json")

    report = {
        "summary": summary,
        "changes_by_kanji": changes_by_kanji,
        "removed_readings_detail": removed_readings_detail,
    }
    with open(REPORT_PATH, "w", encoding="utf-8") as f:
        f.write(json.dumps(report, ensure_ascii=False, indent=2))
    print(f"Report saved to: {REPORT_PATH}")

    removed_words_path, removed_word_count = write_removed_words(changes_by_kanji)
    print(
        f"Removed words list saved to: {removed_words_path} ({removed_word_count} words)"
    )

    if args.apply:
        kanji_data["kanji"] = new_kanji_list
        with open(KANJI_PATH, "w", encoding="utf-8") as f:
            json.dump(kanji_data, f, ensure_ascii=False, indent=2)
            f.write("\n")
        print(f"APPLIED: kanji.json updated at {KANJI_PATH}")

    print()
    print("Done.")


if __name__ == "__main__":
    main()
