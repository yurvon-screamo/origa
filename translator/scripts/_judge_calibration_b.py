"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from datetime import datetime, timezone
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
from _judge_calibration_b_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    PolicyInfeasible,  # noqa: F401
    Policy,  # noqa: F401
    ThresholdFit,  # noqa: F401
    _prf,  # noqa: F401
    _policy_value,  # noqa: F401
    fit_threshold,  # noqa: F401
)


def build_calibration_doc(
    locales: dict,
    policy: Policy,
    heads_sha256: str,
    sampled: int,
    prevalence_bad: float,
    embedding_model: str | None = None,
    sampling_provenance: dict | None = None,
) -> dict:
    """Assemble the calibration file. `sampling_provenance` carries the
    export-time facts recorded at fit via --seed/--pool-rows (either may be
    absent — then the corresponding value stays null)."""
    provenance = {"seed": None, "pool_rows": None, **(sampling_provenance or {})}
    return {
        "format": FORMAT_VERSION,
        "fitted_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "policy": {
            "name": policy.name,
            **({"min": policy.minimum} if policy.minimum is not None else {}),
        },
        "heads_sha256": heads_sha256,
        "embedding_model": embedding_model,
        "sampling": {
            **provenance,
            "sampled": sampled,
            "prevalence_bad": prevalence_bad,
        },
        "locales": locales,
    }
