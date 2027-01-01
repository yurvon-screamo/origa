"""Part of _validate_grammar_v3_b.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations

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


def is_cjk_ideograph(ch: str) -> bool:
    return (
        "\u4e00" <= ch <= "\u9fff"
        or "\u3400" <= ch <= "\u4dbf"
        or "\U00020000" <= ch <= "\U0002a6df"
    )
