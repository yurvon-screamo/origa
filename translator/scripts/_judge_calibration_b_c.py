"""Part of _judge_calibration_b.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from dataclasses import dataclass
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


class PolicyInfeasible(Exception):
    """No threshold satisfies the policy on the given scores."""

    def __init__(self, policy: str, best_value: float):
        self.best_value = best_value
        super().__init__(
            f"policy {policy} infeasible: best achievable {best_value:.3f}"
        )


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


def _prf(tp: int, fp: int, tn: int, fn: int) -> tuple[float, float, float]:
    precision = tp / (tp + fp) if tp + fp else 0.0
    recall = tp / (tp + fn) if tp + fn else 0.0
    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
    return precision, recall, f1


def _policy_value(policy: Policy, precision: float, recall: float) -> float:
    if policy.name == "min_precision":
        return precision
    if policy.name == "min_recall":
        return recall
    return 1.0  # max_f1: every candidate is feasible


def fit_threshold(scored: list[tuple[float, str]], policy: Policy) -> ThresholdFit:
    """Pick the operating point per policy; deterministic on ties.

    Candidates: midpoints between adjacent unique scores plus one edge below
    the minimum (accept-all) and one above the maximum (accept-none).
    """
    if not scored:
        raise ValueError("no scored pairs")
    unique = sorted({s for s, _ in scored})
    mids = [(a + b) / 2 for a, b in zip(unique, unique[1:])]
    edge_low, edge_high = unique[0] - 1.0, unique[-1] + 1.0
    feasible = []
    best_infeasible = 0.0
    for t in [edge_low, *mids, edge_high]:
        tp, fp, tn, fn = confusion_at(t, scored)
        precision, recall, f1 = _prf(tp, fp, tn, fn)
        met = (
            policy.minimum is None
            or _policy_value(policy, precision, recall) >= policy.minimum
        )
        if not met:
            best_infeasible = max(
                best_infeasible, _policy_value(policy, precision, recall)
            )
            continue
        degenerate = t == edge_low or t == edge_high
        fit = ThresholdFit(t, precision, recall, f1, tp, fp, tn, fn, degenerate)
        # max F1; tie -> higher threshold (fewer auto-accepts)
        feasible.append((f1, t, fit))
    if not feasible:
        raise PolicyInfeasible(policy.name, best_infeasible)
    feasible.sort(key=lambda row: (row[0], row[1]))
    return feasible[-1][2]
