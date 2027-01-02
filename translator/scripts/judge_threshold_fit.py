"""Threshold fitting math: confusion at a threshold, policy-feasible
operating-point search, stratified cross-validation of the whole fit,
and the per-locale end-to-end fit entry."""

from __future__ import annotations

import random
import statistics

from judge_calibration_model import (
    CV_FOLDS,
    CV_MIN_PER_CLASS,
    CV_SEED,
    MIN_PAIRS,
    MIN_PER_CLASS,
    InsufficientData,
    LabeledPair,
    Policy,
    PolicyInfeasible,
    ThresholdFit,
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


def good_scores_stats(scores: list[float]) -> dict[str, float]:
    """mean/std/quantiles of good-class scores (for percentile double-confirmation scans)."""

    def quantile(sorted_values: list[float], q: float) -> float:
        pos = (len(sorted_values) - 1) * q
        low, high = int(pos), min(int(pos) + 1, len(sorted_values) - 1)
        return sorted_values[low] + (sorted_values[high] - sorted_values[low]) * (
            pos - low
        )

    ordered = sorted(scores)
    return {
        "mean": statistics.fmean(ordered),
        "std": statistics.stdev(ordered) if len(ordered) > 1 else 0.0,
        "p05": quantile(ordered, 0.05),
        "p50": quantile(ordered, 0.50),
        "p95": quantile(ordered, 0.95),
    }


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


def fit_locale(
    locale: str, pairs: list[LabeledPair], scores: list[float], policy: Policy
) -> dict:
    """Fit one locale end-to-end: guard -> threshold -> CV -> stats -> entry dict.

    `scores` is parallel to `pairs` (raw judge scores).
    """
    if len(scores) != len(pairs):
        raise ValueError(
            f"{locale}: scores ({len(scores)}) and pairs ({len(pairs)}) misaligned"
        )
    if len(pairs) < MIN_PAIRS:
        raise InsufficientData(f"{locale}: {len(pairs)} pairs < {MIN_PAIRS}")
    scored = list(zip(scores, (p.label for p in pairs)))
    n_bad = sum(p.label == "bad" for p in pairs)
    n_good = len(pairs) - n_bad
    if min(n_good, n_bad) < MIN_PER_CLASS:
        raise InsufficientData(
            f"{locale}: per-class counts good={n_good} bad={n_bad} < {MIN_PER_CLASS}"
        )
    fit = fit_threshold(scored, policy)
    good_scores = [s for s, p in zip(scores, pairs) if p.label == "good"]
    return {
        "threshold": fit.threshold,
        "n_good": n_good,
        "n_bad": n_bad,
        "metrics": {"precision": fit.precision, "recall": fit.recall, "f1": fit.f1},
        "confusion": {"tp": fit.tp, "fp": fit.fp, "tn": fit.tn, "fn": fit.fn},
        "degenerate": fit.degenerate,
        "cv": cross_validate(scored, policy),
        "good_stats": good_scores_stats(good_scores),
    }
