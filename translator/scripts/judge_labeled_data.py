"""Labeled-data parsing: the policy spec and the JSONL validation rows
(unknown-but-valid locales warn; structural errors carry row numbers)."""

from __future__ import annotations

import json

from judge_calibration_model import (
    KNOWN_LOCALES,
    LABELS,
    LOCALE_RE,
    LabeledPair,
    Policy,
    ValidationError,
)


def parse_policy(spec: str) -> Policy:
    """Parse "max_f1", "min_precision=0.95" or "min_recall=0.9"."""
    if spec == "max_f1":
        return Policy("max_f1")
    name, sep, raw = spec.partition("=")
    if name not in ("min_precision", "min_recall") or not sep:
        raise ValueError(f"unknown policy {spec!r}")
    return Policy(name, float(raw))


def parse_labeled_pair(obj: object, line_no: int) -> LabeledPair:
    if not isinstance(obj, dict):
        raise ValidationError(f"line {line_no}: not a JSON object")
    required = ("id", "locale", "state", "translation", "label")
    missing = [k for k in required if not isinstance(obj.get(k), str) or not obj.get(k)]
    if missing:
        raise ValidationError(f"line {line_no}: missing or non-string fields {missing}")
    if obj["label"] not in LABELS:
        raise ValidationError(f"line {line_no}: label must be one of {LABELS}")
    if not LOCALE_RE.match(obj["locale"]):
        raise ValidationError(f"line {line_no}: locale must match ^[a-z]{2}$")
    return LabeledPair(
        id=obj["id"],
        locale=obj["locale"],
        state=obj["state"],
        translation=obj["translation"],
        label=obj["label"],
        source=obj.get("source"),
        annotator=obj.get("annotator"),
        note=obj.get("note"),
    )


def validate_labeled_file(lines: list[str]) -> tuple[list[LabeledPair], list[str]]:
    """Parse all lines; return (pairs, warnings). Errors carry row numbers.

    A valid locale outside KNOWN_LOCALES is a warning, not an error: future
    locales are fittable, the runtime lookup stays strict.
    """
    pairs: list[LabeledPair] = []
    errors: list[str] = []
    warnings: list[str] = []
    seen: dict[str, int] = {}
    for line_no, line in enumerate(lines, start=1):
        line = line.strip()
        if not line:
            continue
        try:
            pair = parse_labeled_pair(json.loads(line), line_no)
        except json.JSONDecodeError as exc:
            errors.append(f"line {line_no}: invalid JSON ({exc})")
            continue
        except ValidationError as exc:
            errors.append(str(exc))
            continue
        if pair.id in seen:
            errors.append(
                f"line {line_no}: duplicate id {pair.id!r} (first at line {seen[pair.id]})"
            )
            continue
        seen[pair.id] = line_no
        if pair.locale not in KNOWN_LOCALES:
            warnings.append(
                f"line {line_no}: locale {pair.locale!r} outside {sorted(KNOWN_LOCALES)}"
            )
        pairs.append(pair)
    if errors:
        raise ValidationError(f"{len(errors)} invalid rows:\n" + "\n".join(errors))
    return pairs, warnings
