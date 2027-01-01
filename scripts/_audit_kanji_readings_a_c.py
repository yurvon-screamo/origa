"""Part of _audit_kanji_readings_a.py, extracted without behavior change (uwuwu#3493)."""

KATAKANA_TO_HIRAGANA = str.maketrans(
    "ァアイウエオカキクケコサシスセソタチツテトナニヌネノ"
    "ハヒフヘホマミムメモヤユヨラリルレロワヲン"
    "ッャュョヮ"
    "ガギグゲゴザジズゼゾダヂヅデドバビブベボパピプペポ"
    "ヴ",
    "ぁあいうえおかきくけこさしすせそたちつてとなにぬねの"
    "はひふへほまみむめもやゆよらりるれろわをん"
    "っゃゅょゎ"
    "がぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽ"
    "ゔ",
)


def kata_to_hira(s: str) -> str:
    return s.translate(KATAKANA_TO_HIRAGANA)


def is_kanji(ch: str) -> bool:
    cp = ord(ch)
    return 0x4E00 <= cp <= 0x9FFF or 0x3400 <= cp <= 0x4DBF or 0xF900 <= cp <= 0xFAFF


def parse_furigana_spans(word: str, spans_str: str) -> list[tuple[int, str]]:
    """Return list of (kanji_position_in_word, reading_in_hiragana)."""
    results = []
    for span in spans_str.split(";"):
        span = span.strip()
        if not span:
            continue
        pos_str, reading = span.split(":", 1)
        if "-" in pos_str:
            start_s, end_s = pos_str.split("-", 1)
            start, end = int(start_s), int(end_s)
        else:
            start = end = int(pos_str)
        reading_hira = kata_to_hira(reading)
        for pos in range(start, end + 1):
            if pos < len(word) and is_kanji(word[pos]):
                results.append((pos, reading_hira))
    return results
