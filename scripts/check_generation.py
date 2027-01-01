#!/usr/bin/env python3
"""Local generation checkers (free, no LLM): schema, examples-audit, copy.

Checks a staging/gen/<rule_id>.json against its context:
  1. SCHEMA      — 4 locales × 6 fields present, non-empty, sane lengths;
                   jp_examples >= 3; examples field carries every jp_example.
  2. EXAMPLES    — every jp_example contains at least one keyword from EVERY
                   detection group (same contains-semantics as the production
                   detect_keyword_rules). Skipped for rules without keywords
                   (marked SKIPPED-no_kw, covered by judge/manual review).
  3. COPY        — n-gram overlap vs reference texts (J-nihongo examples and
                   summaries, Hanabira). 10-char grams for Japanese, 5-word
                   grams for other locales. Flag when overlap is high.

Usage: python scripts/check_generation.py <rule_id> [<rule_id>...]
       python scripts/check_generation.py --all
"""

import json
import re
import sys
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _check_generation_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LOCALES,  # noqa: F401
    ngrams_jp,  # noqa: F401
    ngrams_words,  # noqa: F401
    check_copy,  # noqa: F401
)
from _check_generation_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    MIN_FIELD_LEN,  # noqa: F401
    MIN_FIELD_LEN_KO_VI,  # noqa: F401
    check_schema,  # noqa: F401
)
from check_generation_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    STAGING,  # noqa: F401
    check_examples,  # noqa: F401
    run,  # noqa: F401
    main,  # noqa: F401
)


if __name__ == "__main__":
    sys.exit(main())
