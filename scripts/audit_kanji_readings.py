#!/usr/bin/env python3
"""Kanji readings audit: remove dead readings, fix popular_words, ensure chunk coverage."""

import json
import glob
import argparse
from collections import defaultdict
from pathlib import Path
from _cdn_corpus import corpus_dir
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _audit_kanji_readings_main_f import (  # noqa: E402, F401 — extracted helpers (uwuwu#3493)
    _add_best_covering_words,  # noqa: F401
    _covered_reading_indices,  # noqa: F401
    _drop_still_uncovered,  # noqa: F401
    _filter_dead_on_kun,  # noqa: F401
)
from _audit_kanji_readings_main_a import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_26,  # noqa: F401
)
from _audit_kanji_readings_main_b import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_23,  # noqa: F401
)
from _audit_kanji_readings_main_c import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_15,  # noqa: F401
)
from _audit_kanji_readings_main_d import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_9,  # noqa: F401
)
from _audit_kanji_readings_main_e import (  # noqa: E402, F401 — extracted helper (uwuwu#3493)
    _main_part_18,  # noqa: F401
)


from _audit_kanji_readings_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    KATAKANA_TO_HIRAGANA,  # noqa: F401
    kata_to_hira,  # noqa: F401
    is_kanji,  # noqa: F401
    parse_furigana_spans,  # noqa: F401
    word_covers_reading,  # noqa: F401
)
from _audit_kanji_readings_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    build_alive_readings,  # noqa: F401
    reading_matches_on,  # noqa: F401
    reading_matches_kun,  # noqa: F401
    build_furigana_lookup,  # noqa: F401
)
from _audit_kanji_readings_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    JLPT_GLOB,  # noqa: F401
    load_jlpt_lists,  # noqa: F401
    load_jlpt_word_set,  # noqa: F401
)
from _audit_kanji_readings_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CHUNK_GLOB,  # noqa: F401
    load_chunks,  # noqa: F401
)
from _audit_kanji_readings_e import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    JLPT_ORDER,  # noqa: F401
    jlpt_priority,  # noqa: F401
)


ROOT = Path(__file__).resolve().parent.parent
KANJI_PATH = corpus_dir() / "dictionary" / "kanji.json"
FURIGANA_PATH = corpus_dir() / "dictionaries" / "JmdictFurigana.txt"
REPORT_PATH = ROOT / "scripts" / "kanji_audit_changes.json"


def main():
    parser = argparse.ArgumentParser(description="Kanji readings audit")
    parser.add_argument(
        "--apply", action="store_true", help="Apply changes to kanji.json"
    )
    args = parser.parse_args()

    print("=== Kanji Readings Audit ===")
    print(f"Mode: {'APPLY' if args.apply else 'DRY-RUN'}")
    print()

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

    print()
    print("Phase 2: Loading kanji.json...")
    with open(KANJI_PATH, "r", encoding="utf-8") as f:
        kanji_data = json.load(f)
    kanji_list = kanji_data["kanji"]
    print(f"  Total kanji: {len(kanji_list)}")

    removed_readings_detail: list[dict] = []
    changes_by_kanji: dict[str, dict] = {}
    total_on_removed = 0
    total_kun_removed = 0
    total_words_removed = 0
    total_words_added = 0
    kanji_modified = 0

    new_kanji_list = []

    for entry in kanji_list:
        kanji = entry["kanji"]
        jlpt = entry["jlpt"]
        change: dict = {
            "jlpt": jlpt,
            "readings_removed": [],
            "words_removed": [],
            "words_added": [],
            "final_on_readings": list(entry["on_readings"]),
            "final_kun_readings": list(entry["kun_readings"]),
            "final_popular_words": list(entry.get("popular_words", [])),
        }

        alive_set = alive_readings.get(kanji, set())

        (new_on, new_kun, total_on_removed, total_kun_removed) = _filter_dead_on_kun(
            entry,
            kanji,
            alive_set,
            change,
            removed_readings_detail,
            total_on_removed,
            total_kun_removed,
        )

        # Backup alive readings for safety net (Phase 4b)
        alive_on_backup = list(new_on)
        (alive_kun_backup, new_popular, total_words_removed, w) = _main_part_9(
            change, chunks, entry, jlpt_word_set, new_kun, total_words_removed
        )

        # Phase 4: Smart word selection — JLPT-only, ensure every reading is covered
        all_remaining_readings = [(r, "on") for r in new_on] + [
            (r, "kun") for r in new_kun
        ]

        # Step 1: Check which readings are already covered by existing popular_words
        covered_readings = _covered_reading_indices(
            all_remaining_readings, new_popular, kanji, furigana_lookup
        )

        # Step 2: Build JLPT-only candidate pool
        (candidates, w) = _main_part_15(
            chunks, jlpt, jlpt_lists, kanji, lvl, new_popular, w
        )

        # Step 3: For each uncovered reading, find the best JLPT covering word
        uncovered = [
            (i, r, rt)
            for i, (r, rt) in enumerate(all_remaining_readings)
            if i not in covered_readings
        ]
        total_words_added = _add_best_covering_words(
            uncovered,
            candidates,
            new_popular,
            change,
            kanji,
            furigana_lookup,
            covered_readings,
            total_words_added,
        )

        # Step 4: Remove readings that STILL have no covering JLPT word
        still_uncovered = [
            (i, r, rt)
            for i, (r, rt) in enumerate(all_remaining_readings)
            if i not in covered_readings
        ]
        (total_on_removed, total_kun_removed) = _drop_still_uncovered(
            still_uncovered,
            new_on,
            new_kun,
            change,
            removed_readings_detail,
            kanji,
            total_on_removed,
            total_kun_removed,
        )

        # Phase 4b: Safety net — never leave a kanji with 0 readings
        (final_readings_count, new_kun, new_on) = _main_part_18(
            alive_kun_backup, alive_on_backup, change, new_kun, new_on
        )
        (total_words_added, w) = _main_part_23(
            candidates,
            change,
            chunks,
            final_readings_count,
            kanji,
            new_popular,
            total_words_added,
            w,
        )

        kanji_modified = _main_part_26(
            change,
            changes_by_kanji,
            entry,
            kanji,
            kanji_modified,
            new_kanji_list,
            new_kun,
            new_on,
            new_popular,
        )

    # Final validation
    kanji_with_empty_pw = sum(1 for k in new_kanji_list if not k.get("popular_words"))
    pw_in_chunks = sum(
        1
        for k in new_kanji_list
        for w in k.get("popular_words", [])
        if w in chunks and chunks[w].get("russian_translation", "").strip()
    )
    total_pw = sum(len(k.get("popular_words", [])) for k in new_kanji_list)
    coverage = (pw_in_chunks / total_pw * 100) if total_pw > 0 else 0

    summary = {
        "total_kanji": len(new_kanji_list),
        "kanji_modified": kanji_modified,
        "readings_removed": total_on_removed + total_kun_removed,
        "on_readings_removed": total_on_removed,
        "kun_readings_removed": total_kun_removed,
        "popular_words_removed": total_words_removed,
        "popular_words_added": total_words_added,
        "kanji_with_empty_popular_words_after": kanji_with_empty_pw,
        "coverage_percent": round(coverage, 2),
    }

    report = {
        "summary": summary,
        "changes_by_kanji": changes_by_kanji,
        "removed_readings_detail": removed_readings_detail,
    }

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

    if not args.apply:
        print("DRY-RUN: No changes applied to kanji.json")

    report_json = json.dumps(report, ensure_ascii=False, indent=2)
    with open(REPORT_PATH, "w", encoding="utf-8") as f:
        f.write(report_json)
    print(f"Report saved to: {REPORT_PATH}")

    # Save removed popular words for the companion creation guard
    # (KnowledgeSet::create_companion_vocab_cards reads the Rust constant
    # origa/src/dictionary/removed_popular_words.rs — sync it manually
    # after an audit run; see the constant's MAINTENANCE note).
    removed_words = sorted(
        set(w for ch in changes_by_kanji.values() for w in ch["words_removed"])
    )
    removed_words_path = ROOT / "scripts" / "removed_popular_words.json"
    with open(removed_words_path, "w", encoding="utf-8") as f:
        json.dump(removed_words, f, ensure_ascii=False, indent=2)
    print(
        f"Removed words list saved to: {removed_words_path} ({len(removed_words)} words)"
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
