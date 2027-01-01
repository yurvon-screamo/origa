"""Part of _judge_calibration_c.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
import random
import statistics
from typing import Final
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

CV_FOLDS: Final = 5

CV_SEED: Final = 7

CV_MIN_PER_CLASS: Final = 25


def cross_validate(
    scored: list[tuple[float, str]],
    policy: Policy,
    folds: int = CV_FOLDS,
    seed: int = CV_SEED,
) -> dict:
    """Stratified k-fold CV of the whole fit procedure (threshold included).

    Folds where the policy is infeasible are excluded; folds_used records how
    many survived. Returns the object form or {"status": "unavailable", "reason"}.
    """
    rng = random.Random(seed)
    by_class = {
        label: [s for s, lbl in scored if lbl == label] for label in ("good", "bad")
    }
    if min(len(v) for v in by_class.values()) < CV_MIN_PER_CLASS:
        smallest = min(by_class, key=lambda k: len(by_class[k]))
        return {
            "status": "unavailable",
            "reason": f"per-class count {smallest}={len(by_class[smallest])} < {CV_MIN_PER_CLASS}",
        }
    deal: dict[str, list[list[float]]] = {}
    for label, scores in by_class.items():
        rng.shuffle(scores)
        deal[label] = [scores[i::folds] for i in range(folds)]
    fold_f1: list[float] = []
    infeasible = 0
    for fold in range(folds):
        train = [
            (s, "good")
            for i, chunk in enumerate(deal["good"])
            if i != fold
            for s in chunk
        ]
        train += [
            (s, "bad")
            for i, chunk in enumerate(deal["bad"])
            if i != fold
            for s in chunk
        ]
        test = [(s, "good") for s in deal["good"][fold]] + [
            (s, "bad") for s in deal["bad"][fold]
        ]
        try:
            fit = fit_threshold(train, policy)
        except PolicyInfeasible:
            infeasible += 1
            continue
        tp, fp, tn, fn = confusion_at(fit.threshold, test)
        fold_f1.append(_prf(tp, fp, tn, fn)[2])
    if not fold_f1:
        return {
            "status": "unavailable",
            "reason": f"policy infeasible in all {folds} folds",
        }
    return {
        "folds": folds,
        "folds_used": len(fold_f1),
        "f1_mean": statistics.fmean(fold_f1),
        "f1_std": statistics.stdev(fold_f1) if len(fold_f1) > 1 else 0.0,
        **({"infeasible_folds": infeasible} if infeasible else {}),
    }
