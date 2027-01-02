"""Data contracts of the judge calibration: constants, errors and the
labeled-pair / policy / threshold-fit records. Pure definitions — the
parsing lives in judge_labeled_data, the fitting math in
judge_threshold_fit, the runtime lookup in judge_calibration."""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Final


FORMAT_VERSION: Final = 1
LABELS: Final = ("good", "bad")
KNOWN_LOCALES: Final = frozenset({"en", "ru", "ko", "vi"})
LOCALE_RE: Final = re.compile(r"^[a-z]{2}$")
CV_FOLDS: Final = 5
CV_SEED: Final = 7
MIN_PAIRS: Final = 40
MIN_PER_CLASS: Final = 8
CV_MIN_PER_CLASS: Final = 25


class CalibrationError(Exception):
    """Base class for calibration failures (runtime side)."""


class CalibrationLoadError(CalibrationError):
    """Calibration file missing or unreadable."""


class UnknownLocaleError(CalibrationError):
    """No fitted calibration for the requested locale."""


class HeadMismatchError(CalibrationError):
    """Calibration was fitted against different judge heads bytes."""


class ValidationError(Exception):
    """Labeled-file structure errors, with row numbers."""


class PolicyInfeasible(Exception):
    """No threshold satisfies the policy on the given scores."""

    def __init__(self, policy: str, best_value: float):
        self.best_value = best_value
        super().__init__(
            f"policy {policy} infeasible: best achievable {best_value:.3f}"
        )


class InsufficientData(Exception):
    """A locale has too few labeled pairs to fit (see MIN_PAIRS / MIN_PER_CLASS)."""


@dataclass(frozen=True)
class LabeledPair:
    id: str
    locale: str
    state: str
    translation: str
    label: str
    source: str | None = None
    annotator: str | None = None
    note: str | None = None


@dataclass(frozen=True)
class Policy:
    name: str  # max_f1 | min_precision | min_recall
    minimum: float | None = None


@dataclass(frozen=True)
class ThresholdFit:
    threshold: float
    precision: float
    recall: float
    f1: float
    tp: int
    fp: int
    tn: int
    fn: int
    degenerate: bool  # accept-all or accept-none
