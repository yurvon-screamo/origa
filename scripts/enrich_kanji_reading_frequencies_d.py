"""Part of enrich_kanji_reading_frequencies.py, extracted without behavior change (uwuwu#3493)."""

import argparse
import json
import sys
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _enrich_kanji_reading_frequencies_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    compute_frequencies,  # noqa: F401
    build_words_by_kanji,  # noqa: F401
    validate_coverage,  # noqa: F401
    sanity_overcount,  # noqa: F401
)
from _enrich_kanji_reading_frequencies_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    RARE_THRESHOLD,  # noqa: F401
    SPOTLIGHT,  # noqa: F401
    validate_spotlight,  # noqa: F401
)
from enrich_kanji_reading_frequencies_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    _FREQ_BLOCK_RE,  # noqa: F401
    _collapse_frequency_blocks,  # noqa: F401
)
import audit_kanji_readings as audit  # noqa: E402
from _cdn_corpus import corpus_dir  # noqa: E402 — after sys.path bootstrap

FURIGANA_PATH = audit.FURIGANA_PATH

KANJI_PATH = corpus_dir() / "dictionary" / "kanji.json"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--apply", action="store_true", help="Write enriched kanji.json"
    )
    parser.add_argument(
        "--validate", action="store_true", help="Run validation checks only"
    )
    args = parser.parse_args()

    if args.validate and args.apply:
        print("error: --validate and --apply are mutually exclusive", file=sys.stderr)
        return 2

    print("=== enrich_kanji_reading_frequencies ===")
    print(
        f"Mode: {'APPLY' if args.apply else 'VALIDATE' if args.validate else 'DRY-RUN'}"
    )
    print()

    print("Loading kanji.json...")
    with open(KANJI_PATH, "r", encoding="utf-8") as f:
        kanji_data = json.load(f)
    kanji_list = kanji_data["kanji"]
    print(f"  Total kanji: {len(kanji_list)}")

    print("Building furigana lookup (this takes a few seconds)...")
    furigana_lookup = audit.build_furigana_lookup(FURIGANA_PATH)
    print(f"  Words in furigana lookup: {len(furigana_lookup)}")

    print("Building kanji -> words index...")
    words_by_kanji = build_words_by_kanji(furigana_lookup)
    print(f"  Kanji chars in corpus: {len(words_by_kanji)}")

    print("Computing per-reading frequencies...")
    freq_map = compute_frequencies(kanji_list, furigana_lookup, words_by_kanji)
    total_readings = sum(len(f) for f in freq_map.values())
    rare_count = sum(
        1 for f in freq_map.values() for freq in f.values() if freq <= RARE_THRESHOLD
    )
    print(f"  Total readings covered: {total_readings}")
    print(
        f"  Rare readings (freq <= {RARE_THRESHOLD}): {rare_count} "
        f"({100 * rare_count / total_readings:.1f}%)"
    )

    print()
    print("Coverage check: every reading has a frequency entry...")
    coverage_errors = validate_coverage(kanji_list, freq_map)
    if coverage_errors:
        print("  FAIL:")
        for e in coverage_errors[:20]:
            print(e)
        if len(coverage_errors) > 20:
            print(f"  ... and {len(coverage_errors) - 20} more")
        return 1
    print("  OK")

    print()
    print("Spotlight validation (known frequency anchors)...")
    spotlight_errors = validate_spotlight(freq_map)
    if spotlight_errors:
        print("  FAIL:")
        for e in spotlight_errors:
            print(e)
        return 1
    print("  OK")

    print()
    print("Sanity: over-counting check (prefix-match inflation)...")
    warnings = sanity_overcount(kanji_list, freq_map, words_by_kanji)
    if warnings:
        print(f"  WARN ({len(warnings)} kanji):")
        for w in warnings[:10]:
            print(w)
        if len(warnings) > 10:
            print(f"  ... and {len(warnings) - 10} more")
    else:
        print("  OK (no warnings)")

    if args.validate:
        print()
        print("Validation passed.")
        return 0

    if not args.apply:
        print()
        print("Dry-run complete. Re-run with --apply to write kanji.json.")
        return 0

    print()
    print("Applying enrichment to kanji.json...")
    size_before = KANJI_PATH.stat().st_size
    for entry in kanji_list:
        kanji = entry["kanji"]
        entry["reading_frequencies"] = freq_map[kanji]

    tmp_path = KANJI_PATH.with_suffix(".json.tmp")
    # Serialize with indent=2 for readability, then collapse reading_frequencies
    # dicts into single lines — the rest of the entry keeps multi-line format,
    # but the freq map is dense and looks better inline. Saves ~600KB.
    json_str = json.dumps(kanji_data, ensure_ascii=False, indent=2)
    json_str = _collapse_frequency_blocks(json_str)
    tmp_path.write_text(json_str, encoding="utf-8")
    tmp_path.replace(KANJI_PATH)
    size_after = KANJI_PATH.stat().st_size
    print(f"  Size: {size_before} -> {size_after} bytes (+{size_after - size_before})")
    print("Done.")
    return 0
