"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_calibration_a_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FORMAT_VERSION,  # noqa: F401
    CalibrationError,  # noqa: F401
    CalibrationLoadError,  # noqa: F401
    UnknownLocaleError,  # noqa: F401
    Calibration,  # noqa: F401
)


def confusion_at(
    threshold: float, scored: list[tuple[float, str]]
) -> tuple[int, int, int, int]:
    """Return (tp, fp, tn, fn) for prediction ok = score >= threshold."""
    tp = fp = tn = fn = 0
    for score, label in scored:
        accepted = score >= threshold
        good = label == "good"
        tp += accepted and good
        fp += accepted and not good
        tn += not accepted and not good
        fn += not accepted and good
    return tp, fp, tn, fn
