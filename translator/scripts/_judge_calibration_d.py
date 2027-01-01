"""Part of judge_calibration.py, extracted without behavior change (uwuwu#3493)."""
from __future__ import annotations
import json
import os
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Final
import sys as _sys_3493
from pathlib import Path as _Path_3493

if str(_Path_3493(__file__).resolve().parent) not in _sys_3493.path:
    _sys_3493.path.insert(0, str(_Path_3493(__file__).resolve().parent))

from _judge_calibration_d_c import (  # noqa: E402 — re-exported after split (uwuwu#3493)
    LABELS,
    KNOWN_LOCALES,
    LOCALE_RE,
    ValidationError,
    LabeledPair,
    parse_labeled_pair,
    validate_labeled_file,
)





def heads_path_from_env(environ: dict | None = None) -> Path:
    """Path to origa-judge.pt (runtime + fit must use the same bytes)."""
    environ = os.environ if environ is None else environ
    return Path(environ.get("ORIGA_JUDGE_HEADS", "model/origa-judge.pt"))




