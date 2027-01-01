"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import os
from pathlib import Path
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_calibration_d_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LABELS,  # noqa: F401
    KNOWN_LOCALES,  # noqa: F401
    LOCALE_RE,  # noqa: F401
    ValidationError,  # noqa: F401
    LabeledPair,  # noqa: F401
    parse_labeled_pair,  # noqa: F401
    validate_labeled_file,  # noqa: F401
)


def heads_path_from_env(environ: dict | None = None) -> Path:
    """Path to origa-judge.pt (runtime + fit must use the same bytes)."""
    environ = os.environ if environ is None else environ
    return Path(environ.get("ORIGA_JUDGE_HEADS", "model/origa-judge.pt"))
