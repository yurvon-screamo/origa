#!/usr/bin/env python3
"""Enrich cdn/dictionary/kanji.json with per-reading frequency data.

Adds a `reading_frequencies` map to each kanji entry, keyed by reading
exactly as it appears in on_readings/kun_readings, with the count of words
in the JmdictFurigana corpus that demonstrate this reading for this kanji.

Run order: `audit_kanji_readings.py --apply` MUST run first (it removes dead
readings). This script only adds the frequency map; it does not touch
on_readings, kun_readings, used_in, popular_words, radicals, or descriptions.

Usage:
    python scripts/enrich_kanji_reading_frequencies.py             # dry-run + validate
    python scripts/enrich_kanji_reading_frequencies.py --apply     # write kanji.json
    python scripts/enrich_kanji_reading_frequencies.py --validate  # validate only
"""

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path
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
from enrich_kanji_reading_frequencies_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FURIGANA_PATH,  # noqa: F401
    KANJI_PATH,  # noqa: F401
    main,  # noqa: F401
)


ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import audit_kanji_readings as audit  # noqa: E402
from _cdn_corpus import corpus_dir  # noqa: E402 — after sys.path bootstrap


# (kanji, reading, type, expected_min_freq, expected_rare)
# Anchors derived from analyze_reading_frequencies.py spotlight output.


if __name__ == "__main__":
    sys.exit(main())
