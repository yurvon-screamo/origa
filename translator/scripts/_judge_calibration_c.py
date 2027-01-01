"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_calibration_a import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    FORMAT_VERSION,  # noqa: F401
    CalibrationError,  # noqa: F401
    CalibrationLoadError,  # noqa: F401
    UnknownLocaleError,  # noqa: F401
    confusion_at,  # noqa: F401
    Calibration,  # noqa: F401
)
from _judge_calibration_b import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    PolicyInfeasible,  # noqa: F401
    Policy,  # noqa: F401
    ThresholdFit,  # noqa: F401
    _prf,  # noqa: F401
    _policy_value,  # noqa: F401
    fit_threshold,  # noqa: F401
    build_calibration_doc,  # noqa: F401
)
from _judge_calibration_c_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CV_FOLDS,  # noqa: F401
    CV_SEED,  # noqa: F401
    CV_MIN_PER_CLASS,  # noqa: F401
    cross_validate,  # noqa: F401
)


class HeadMismatchError(CalibrationError):
    """Calibration was fitted against different judge heads bytes."""
