"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import random
import statistics
from typing import Final
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_calibration_a import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    FORMAT_VERSION,
    CalibrationError,
    CalibrationLoadError,
    UnknownLocaleError,
    confusion_at,
    Calibration,
)
from _judge_calibration_b import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    PolicyInfeasible,
    Policy,
    ThresholdFit,
    _prf,
    _policy_value,
    fit_threshold,
    build_calibration_doc,
)
from _judge_calibration_c_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    CV_FOLDS,
    CV_SEED,
    CV_MIN_PER_CLASS,
    cross_validate,
)





class HeadMismatchError(CalibrationError):
    """Calibration was fitted against different judge heads bytes."""

