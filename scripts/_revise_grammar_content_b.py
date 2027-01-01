"""Part of revise_grammar_content.py, extracted without behavior change (uwuwu#3493)."""

import re
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _revise_grammar_content_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CONTENT_FIELDS,  # noqa: F401
    LOCALES,  # noqa: F401
    MIN_EXAMPLES,  # noqa: F401
    validate_revision,  # noqa: F401
)
from _revise_grammar_content_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CORPUS,  # noqa: F401
    load_references,  # noqa: F401
    cmd_apply,  # noqa: F401
)


def _bigrams(s: str) -> set[str]:
    return {s[i : i + 2] for i in range(len(s) - 1)} if len(s) > 1 else {s}


def _example_jp_count(examples: str) -> int:
    return len([line for line in examples.split("\n") if re.search(r"[ぁ-ヿ]", line)])
