"""Part of audit_kanji_readings.py, extracted without behavior change (uwuwu#3493)."""

JLPT_ORDER = ["N5", "N4", "N3", "N2", "N1"]


def jlpt_priority(level: str) -> int:
    return JLPT_ORDER.index(level) if level in JLPT_ORDER else 99
