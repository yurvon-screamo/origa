#!/usr/bin/env python3
"""Per-locale calibration of judge absolute scores (issue #713).

Pure logic + data contracts: no torch, no network. Both judge_api.py (runtime
verdicts) and calibrate_judge.py (CLI: export/import/fit) build on this module.

Labeled pair (JSONL row):
    {"id": str, "locale": "^[a-z]{2}$", "state": str, "translation": str,
     "label": "good"|"bad", "source"?: str, "annotator"?: str, "note"?: str}

Calibration file (format 1):
    {"format": 1,
     "fitted_at": ISO-8601 UTC,
     "policy": {"name": "max_f1"|"min_precision"|"min_recall", "min"?: float},
     "heads_sha256": str,                  # SHA256 of the exact .pt bytes fitted against
     "embedding_model": str | null,        # model id reported by the embeddings API at fit
     "sampling": {"seed": int|null,        # export-time fact, carried via --seed/--pool-rows
                  "pool_rows": int|null,   # export-time fact
                  "sampled": int,          # labeled rows used by this fit
                  "prevalence_bad": float} # computed by fit from labels (never null)
     "locales": {lc: {"threshold": float, "n_good": int, "n_bad": int,
                      "metrics": {"precision", "recall", "f1"},
                      "confusion": {"tp", "fp", "tn", "fn"},
                      "degenerate": bool,  # accept-all / accept-none threshold
                      "cv": {"folds": 5, "folds_used": int, "f1_mean": float, "f1_std": float,
                             "infeasible_folds"?: int}   # optional key
                            | {"status": "unavailable", "reason": str}}}}

Threshold semantics: ok = score >= threshold. Ties go to "good".
Policies: max_f1; min_precision=X / min_recall=X keep only feasible candidates,
then max F1; equal F1 -> higher threshold (fewer auto-accepts, deterministic).
An infeasible policy raises PolicyInfeasible(best_value).

Method requirements:
  - the labeled sample must be a plain random sample from the production flow
    (balanced pools distort score-conditional class rates and make committed
    P/R/F1 wrong for production prevalence);
  - fit against the exact .pt bytes that runtime will load (heads_sha256 is a
    byte hash of the heads file; a HF re-publish changes the bytes);
  - fit with the same encoder serving recipe as runtime (MEAN pooling,
    TRITON_ATTN — see hf/origa-judge.md).

Guards: a locale needs >= MIN_PAIRS pairs and >= MIN_PER_CLASS per class to fit;
cross-validation runs only at >= CV_MIN_PER_CLASS per class (5 stratified folds,
seed CV_SEED; folds where the policy is infeasible are excluded and folds_used
records how many survived).
"""

from __future__ import annotations

import hashlib
import json
import os
import random
import re
import statistics
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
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
from _judge_calibration_c import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    CV_FOLDS,  # noqa: F401
    CV_SEED,  # noqa: F401
    CV_MIN_PER_CLASS,  # noqa: F401
    HeadMismatchError,  # noqa: F401
    cross_validate,  # noqa: F401
)
from _judge_calibration_d import (  # noqa: E402, F401 — re-exported after split (uwuwu#3493)
    LABELS,  # noqa: F401
    KNOWN_LOCALES,  # noqa: F401
    LOCALE_RE,  # noqa: F401
    heads_path_from_env,  # noqa: F401
    ValidationError,  # noqa: F401
    LabeledPair,  # noqa: F401
    parse_labeled_pair,  # noqa: F401
    validate_labeled_file,  # noqa: F401
)


MIN_PAIRS: Final = 40
MIN_PER_CLASS: Final = 8


def calibration_path_from_env(environ: dict | None = None) -> Path:
    """Path to judge_calibration.json (default: translator/calibration/)."""
    environ = os.environ if environ is None else environ
    default = (
        Path(__file__).resolve().parent.parent
        / "calibration"
        / "judge_calibration.json"
    )
    return Path(environ.get("ORIGA_JUDGE_CALIBRATION", str(default)))


class InsufficientData(Exception):
    """A locale has too few labeled pairs to fit (see MIN_PAIRS / MIN_PER_CLASS)."""


def parse_policy(spec: str) -> Policy:
    """Parse "max_f1", "min_precision=0.95" or "min_recall=0.9"."""
    if spec == "max_f1":
        return Policy("max_f1")
    name, sep, raw = spec.partition("=")
    if name not in ("min_precision", "min_recall") or not sep:
        raise ValueError(f"unknown policy {spec!r}")
    return Policy(name, float(raw))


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


def verify_head_hash(expected_sha256: str, heads_path: Path) -> None:
    """Fail loud when the loaded heads bytes differ from the fitted ones."""
    digest = hashlib.sha256(heads_path.read_bytes()).hexdigest()
    if digest != expected_sha256:
        raise HeadMismatchError(
            f"calibration was fitted against different judge heads: "
            f"fitted {expected_sha256[:12]}…, loaded {digest[:12]}… ({heads_path}). "
            f"Re-fit with calibrate_judge.py against this exact .pt file."
        )
