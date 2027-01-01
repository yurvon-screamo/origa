"""Part of _judge_calibration_a.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import json
from pathlib import Path
from typing import Final

FORMAT_VERSION: Final = 1


class CalibrationError(Exception):
    """Base class for calibration failures (runtime side)."""


class CalibrationLoadError(CalibrationError):
    """Calibration file missing or unreadable."""


class UnknownLocaleError(CalibrationError):
    """No fitted calibration for the requested locale."""


class Calibration:
    """Loaded calibration file: per-locale thresholds + lookup."""

    def __init__(self, doc: dict):
        self.doc = doc

    @classmethod
    def load(cls, path: Path) -> Calibration:
        if not path.exists():
            raise CalibrationLoadError(
                f"calibration file not found: {path}. "
                f"Fit one with calibrate_judge.py (issue #713); "
                f"until then use ranking (Best-of-N), not absolute verdicts."
            )
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise CalibrationLoadError(
                f"corrupted calibration file {path}: {exc}"
            ) from exc
        if not isinstance(doc, dict) or doc.get("format") != FORMAT_VERSION:
            raise CalibrationLoadError(f"unsupported calibration format in {path}")
        if not isinstance(doc.get("heads_sha256"), str):
            raise CalibrationLoadError(f"calibration file {path} has no heads_sha256")
        locales = doc.get("locales")
        if not isinstance(locales, dict):
            raise CalibrationLoadError(f"calibration file {path} has no locales map")
        for locale, entry in locales.items():
            if not isinstance(entry, dict) or not isinstance(
                entry.get("threshold"), (int, float)
            ):
                raise CalibrationLoadError(
                    f"calibration file {path}: locale {locale!r} has no numeric threshold"
                )
        return cls(doc)

    def entry(self, locale: str) -> dict:
        locales = self.doc.get("locales") or {}
        if locale not in locales:
            raise UnknownLocaleError(
                f"no calibration for locale {locale!r} "
                f"(fitted: {sorted(locales)}). Sample and label pairs with "
                f"calibrate_judge.py export/import, then fit (issue #713)."
            )
        return locales[locale]

    def decide(self, locale: str, score: float) -> bool:
        return score >= self.entry(locale)["threshold"]
