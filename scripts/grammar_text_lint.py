"""Text-level lint of one locale entry: slop markers and shape.

Emoji and non-JIS CJK in any text field, unusual characters, the
bold-lead-glued-by-one-newline regression (#2585), and the shapes of
`examples` / `how_to_form`. Elemental checks only — what a field must
contain structurally lives in grammar_rule_validation.
"""

from __future__ import annotations

import re
import unicodedata

from grammar_validation_report import Report

# Emoji / slop markers: pictographs, symbols, variation selectors, ZWJ.
# Deliberately broad; arrows (U+2192 →) and CJK punctuation stay allowed.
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

# Bold lead at the start of a line (leading indent allowed) glued to the
# following text by a single newline instead of a blank-line separator —
# regression guard for the #2585 content pass (its NFT-1). Run-in leads
# ("**Lead**: text", "**Lead:** text") sit on the same line and stay clean,
# as do a blank/whitespace-only separator line and an empty tail.
BOLD_LEAD_GLUED_RE = re.compile(
    r"^[ \t]*\*\*(?=[^*\r\n]*\S)([^*\r\n]+)\*\*\r?\n(?=[ \t]*\S)",
    re.MULTILINE,
)

# Characters outside JIS X 0213 that legitimately appear in grammar content.
ALLOWED_NON_JIS = set(
    "～〜…‥ー―‐－—–☺"  # tildes, ellipsis, dashes (em/en included: house style)
    "→←↔↑↓⇒⇔"  # arrows used in explanations
    "<>=+*#`|_\\/~%^&$@!?\"'()[]{}.,;:- "  # ASCII printable (markdown)
    " "
    "（）《》「」『』・，、。：；！？＜＞＝＋＊"
) | {chr(c) for c in range(0x21, 0x7F)}


def is_jis_or_allowed(char: str) -> bool:
    if char in ALLOWED_NON_JIS:
        return True
    if char.isascii():
        return True
    try:
        char.encode("euc_jis_2004")
        return True
    except UnicodeEncodeError:
        return False


def validate_bold_leads(explanation: object, loc: str, report: Report) -> None:
    if not isinstance(explanation, str):
        return  # non-string is already an ERROR in the required-fields loop
    for match in BOLD_LEAD_GLUED_RE.finditer(explanation):
        lead = match.group(1)
        if not lead.strip():
            continue
        report.error(
            loc,
            f"bold lead {lead!r} in 'explanation' is glued to the following "
            f"text by a single newline - separate it with a blank line (#2585)",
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


def is_cjk_ideograph(ch: str) -> bool:
    return (
        "\u4e00" <= ch <= "\u9fff"
        or "\u3400" <= ch <= "\u4dbf"
        or "\U00020000" <= ch <= "\U0002a6df"
    )
