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
from datetime import datetime, timezone
from pathlib import Path

from judge_calibration_model import (
    CV_FOLDS,
    CV_MIN_PER_CLASS,
    CV_SEED,
    FORMAT_VERSION,
    KNOWN_LOCALES,
    LABELS,
    LOCALE_RE,
    MIN_PAIRS,
    MIN_PER_CLASS,
    CalibrationError,
    CalibrationLoadError,
    HeadMismatchError,
    InsufficientData,
    LabeledPair,
    Policy,
    PolicyInfeasible,
    ThresholdFit,
    UnknownLocaleError,
    ValidationError,
)
from judge_labeled_data import parse_labeled_pair, parse_policy, validate_labeled_file
from judge_threshold_fit import (
    confusion_at,
    cross_validate,
    fit_locale,
    fit_threshold,
    good_scores_stats,
)

# Re-exported public surface: calibrate_judge.py, judge_api.py and the tests
# address the whole contract through this module (`import judge_calibration`).
__all__ = [
    "CV_FOLDS",
    "CV_MIN_PER_CLASS",
    "CV_SEED",
    "FORMAT_VERSION",
    "KNOWN_LOCALES",
    "LABELS",
    "LOCALE_RE",
    "MIN_PAIRS",
    "MIN_PER_CLASS",
    "Calibration",
    "CalibrationError",
    "CalibrationLoadError",
    "HeadMismatchError",
    "InsufficientData",
    "LabeledPair",
    "Policy",
    "PolicyInfeasible",
    "ThresholdFit",
    "UnknownLocaleError",
    "ValidationError",
    "build_calibration_doc",
    "calibration_path_from_env",
    "confusion_at",
    "cross_validate",
    "fit_locale",
    "fit_threshold",
    "good_scores_stats",
    "heads_path_from_env",
    "parse_labeled_pair",
    "parse_policy",
    "validate_labeled_file",
    "verify_head_hash",
]


def heads_path_from_env(environ: dict | None = None) -> Path:
    """Path to origa-judge.pt (runtime + fit must use the same bytes)."""
    environ = os.environ if environ is None else environ
    return Path(environ.get("ORIGA_JUDGE_HEADS", "model/origa-judge.pt"))


def calibration_path_from_env(environ: dict | None = None) -> Path:
    """Path to judge_calibration.json (default: translator/calibration/)."""
    environ = os.environ if environ is None else environ
    default = (
        Path(__file__).resolve().parent.parent
        / "calibration"
        / "judge_calibration.json"
    )
    return Path(environ.get("ORIGA_JUDGE_CALIBRATION", str(default)))


def verify_head_hash(expected_sha256: str, heads_path: Path) -> None:
    """Fail loud when the loaded heads bytes differ from the fitted ones."""
    digest = hashlib.sha256(heads_path.read_bytes()).hexdigest()
    if digest != expected_sha256:
        raise HeadMismatchError(
            f"calibration was fitted against different judge heads: "
            f"fitted {expected_sha256[:12]}…, loaded {digest[:12]}… ({heads_path}). "
            f"Re-fit with calibrate_judge.py against this exact .pt file."
        )


class Calibration:
    """Loaded calibration file: per-locale thresholds + lookup."""

    def __init__(self, doc: dict):
        self.doc = doc

    @classmethod
    def load(cls, path: Path) -> Calibration:
        if not path.exists():
            raise CalibrationLoadError(
                f"calibration file not found: {path}. "
                f"Fit one with calibrate_judge.py (issue #713); "
                f"until then use ranking (Best-of-N), not absolute verdicts."
            )
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise CalibrationLoadError(
                f"corrupted calibration file {path}: {exc}"
            ) from exc
        if not isinstance(doc, dict) or doc.get("format") != FORMAT_VERSION:
            raise CalibrationLoadError(f"unsupported calibration format in {path}")
        if not isinstance(doc.get("heads_sha256"), str):
            raise CalibrationLoadError(f"calibration file {path} has no heads_sha256")
        locales = doc.get("locales")
        if not isinstance(locales, dict):
            raise CalibrationLoadError(f"calibration file {path} has no locales map")
        for locale, entry in locales.items():
            if not isinstance(entry, dict) or not isinstance(
                entry.get("threshold"), (int, float)
            ):
                raise CalibrationLoadError(
                    f"calibration file {path}: locale {locale!r} has no numeric threshold"
                )
        return cls(doc)

    def entry(self, locale: str) -> dict:
        locales = self.doc.get("locales") or {}
        if locale not in locales:
            raise UnknownLocaleError(
                f"no calibration for locale {locale!r} "
                f"(fitted: {sorted(locales)}). Sample and label pairs with "
                f"calibrate_judge.py export/import, then fit (issue #713)."
            )
        return locales[locale]

    def decide(self, locale: str, score: float) -> bool:
        return score >= self.entry(locale)["threshold"]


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
