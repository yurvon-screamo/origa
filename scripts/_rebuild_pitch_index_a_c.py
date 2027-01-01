"""Part of _rebuild_pitch_index_a.py, extracted without behavior change (uwuwu#3493)."""


def _has_kanji(text: str) -> bool:
    for ch in text:
        cp = ord(ch)
        if 0x4E00 <= cp <= 0x9FFF or 0x3400 <= cp <= 0x4DBF or 0xF900 <= cp <= 0xFAFF:
            return True
    return False
