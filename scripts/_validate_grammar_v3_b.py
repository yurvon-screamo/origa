"""Part of validate_grammar_v3.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import re
import unicodedata
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _validate_grammar_v3_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    NUANCE_TAGS,  # noqa: F401
    Report,  # noqa: F401
    validate_nuances,  # noqa: F401
)
from _validate_grammar_v3_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    ALLOWED_NON_JIS,  # noqa: F401
    is_jis_or_allowed,  # noqa: F401
    is_cjk_ideograph,  # noqa: F401
)


EMOJI_RE = re.compile(
    "["
    "\U0001f000-\U0001faff"  # pictographic blocks (incl. regional indicators, supplemental symbols)
    "\U00002600-\U000027bf"  # misc symbols + dingbats (incl. check/cross marks and hearts)
    "\U00002b00-\U00002bff"  # arrows/stars block
    "\U0000fe00-\U0000fe0f"  # variation selectors
    "\U0000200d"  # ZWJ
    "\U000020e3"  # combining enclosing keycap
    "]"
)


def lint_text_fields(c: dict, loc: str, report: Report) -> None:
    for field, value in c.items():
        if not isinstance(value, str):
            continue
        for match in EMOJI_RE.finditer(value):
            report.error(
                loc,
                f"emoji in {field!r}: {match.group()!r} (U+{ord(match.group()):04X})",
            )
        bad_chars = sorted(
            {
                ch
                for ch in value
                if not is_jis_or_allowed(ch)
                and not ch.isalnum()
                and unicodedata.category(ch) not in {"Ll", "Lu", "Lt", "Lm", "Lo", "Nd"}
            }
        )
        # alnum covers Cyrillic; CJK ideographs fall into Lo, checked via JIS below.
        non_jis_cjk = sorted(
            {ch for ch in value if is_cjk_ideograph(ch) and not is_jis_or_allowed(ch)}
        )
        if non_jis_cjk:
            report.error(loc, f"non-JIS CJK chars in {field!r}: {''.join(non_jis_cjk)}")
        if bad_chars:
            report.warn(loc, f"unusual chars in {field!r}: {''.join(bad_chars)}")

    examples = c.get("examples")
    if isinstance(examples, str) and examples.strip():
        # A leading bold group label ("**Hearsay:**") before the first fence
        # is a legitimate structure for combined rules.
        stripped_examples = re.sub(r"^(\*\*[^*]+\*\*\s*\n?)+", "", examples.lstrip())
        if not stripped_examples.startswith("```"):
            report.warn(loc, "examples does not start with a code fence")
    how_to_form = c.get("how_to_form")
    if (
        isinstance(how_to_form, str)
        and how_to_form.strip()
        and "|" not in how_to_form
        and "```" not in how_to_form
    ):
        report.warn(loc, "how_to_form has neither table nor code fence")
