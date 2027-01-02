"""Mark kanji and grammar rules with Origa steps (uwuwu#3164, LV-3164-10).

Pure functions over parsed corpus JSON; the file I/O lives in
``mark_content_steps.py``. The rule is the owner's decision of 02.01.2027:

* band by the JLPT tag: N5 -> A1, N4 -> A2, N3 -> B1, N2 -> B2, N1 -> C1;
  C2 stays empty for kanji and grammar;
* three tiers inside the band: kanji by ``used_in`` descending, grammar by
  the order of rules in the file (rules carry no frequency field);
* an override file lists the owner's manual exceptions.

Tier sizes split a band as evenly as thirds allow: with ``n = 3q + r`` the
first ``r`` tiers get ``q + 1`` items. Ties on ``used_in`` break by code
point so the marking is deterministic.
"""

from __future__ import annotations

from typing import Final

BAND_OF_JLPT: Final[dict[str, str]] = {
    "N5": "A1",
    "N4": "A2",
    "N3": "B1",
    "N2": "B2",
    "N1": "C1",
}

KANJI_FILE: Final[str] = "dictionary/kanji.json"
GRAMMAR_FILE: Final[str] = "grammar/grammar_v3.json"
OVERRIDES_FILE: Final[str] = "scripts/data/step_marking_overrides.json"


class MarkingError(ValueError):
    """A corpus entry the rule cannot place."""


def split_sizes(count: int, parts: int = 3) -> list[int]:
    """Sizes of ``parts`` near-equal groups summing to ``count``."""
    if count < 0 or parts <= 0:
        raise MarkingError(f"cannot split count={count} into parts={parts}")
    quotient, remainder = divmod(count, parts)
    return [quotient + (1 if index < remainder else 0) for index in range(parts)]


def step_name(band: str, tier: int) -> str:
    """``A1`` + tier 1 -> ``A1-1``; the one-step band C2 has no tier."""
    if band == "C2":
        return "C2"
    if not 1 <= tier <= 3:
        raise MarkingError(f"tier {tier} outside 1..3 for band {band}")
    return f"{band}-{tier}"


def _mark_band(items: list[str], band: str) -> dict[str, str]:
    marked: dict[str, str] = {}
    cursor = 0
    for tier, size in enumerate(split_sizes(len(items)), start=1):
        for key in items[cursor : cursor + size]:
            marked[key] = step_name(band, tier)
        cursor += size
    return marked


def mark_kanji(
    kanji: list[dict], overrides: dict[str, str] | None = None
) -> dict[str, str]:
    """Step per kanji character: JLPT band, tiers by ``used_in`` descending."""
    overrides = overrides or {}
    by_band: dict[str, list[tuple[int, str]]] = {}
    for entry in kanji:
        character = entry.get("kanji", "")
        if len(character) != 1:
            raise MarkingError(f"kanji entry without a single character: {character!r}")
        band = BAND_OF_JLPT.get(entry.get("jlpt", ""))
        if band is None:
            raise MarkingError(f"kanji {character}: unknown JLPT {entry.get('jlpt')!r}")
        by_band.setdefault(band, []).append((-int(entry.get("used_in", 0)), character))
    marked: dict[str, str] = {}
    for band in sorted(by_band):
        ordered = [character for _, character in sorted(by_band[band])]
        marked.update(_mark_band(ordered, band))
    for character, step in overrides.items():
        if character not in marked:
            raise MarkingError(f"kanji override for an unknown kanji: {character}")
        validate_step(step)
        marked[character] = step
    return marked


def mark_grammar(
    rules: list[dict], overrides: dict[str, str] | None = None
) -> dict[str, str]:
    """Step per rule id: JLPT band, tiers by the order of rules in the file."""
    overrides = overrides or {}
    by_band: dict[str, list[str]] = {}
    for entry in rules:
        rule_id = entry.get("rule_id", "")
        band = BAND_OF_JLPT.get(entry.get("level", ""))
        if band is None:
            raise MarkingError(f"rule {rule_id}: unknown JLPT {entry.get('level')!r}")
        by_band.setdefault(band, []).append(rule_id)
    marked: dict[str, str] = {}
    for band in sorted(by_band):
        marked.update(_mark_band(by_band[band], band))
    for rule_id, step in overrides.items():
        if rule_id not in marked:
            raise MarkingError(f"grammar override for an unknown rule: {rule_id}")
        validate_step(step)
        marked[rule_id] = step
    return marked


def validate_step(step: str) -> None:
    """A step is ``A1-1`` … ``C1-3`` or ``C2``."""
    if step == "C2":
        return
    band, _, tier = step.partition("-")
    if band not in ("A1", "A2", "B1", "B2", "C1", "C2") or tier not in ("1", "2", "3"):
        raise MarkingError(f"unknown step: {step}")


def _rule_title(rule: dict) -> str:
    content = rule.get("content", {})
    russian = content.get("Russian") if isinstance(content, dict) else None
    title = russian.get("title") if isinstance(russian, dict) else None
    return str(title or rule.get("rule_id", ""))


def boundary_report(
    kanji: list[dict],
    rules: list[dict],
    marked_kanji: dict[str, str],
    marked_rules: dict[str, str],
) -> list[str]:
    """Tier boundaries for the owner's approval: the size and the
    ``used_in`` span of every kanji tier with its cut neighbours, and the
    first and last rule title of every grammar tier. Grammar is cut by file
    order, not by frequency; the report says so on every grammar line."""
    lines: list[str] = []
    for band in ("A1", "A2", "B1", "B2", "C1"):
        band_kanji = [e for e in kanji if BAND_OF_JLPT.get(e.get("jlpt")) == band]
        band_kanji.sort(key=lambda e: (-int(e.get("used_in", 0)), e["kanji"]))
        band_rules = [r for r in rules if BAND_OF_JLPT.get(r.get("level")) == band]
        lines.append(f"{band}: kanji {len(band_kanji)}, rules {len(band_rules)}")
        for tier in (1, 2, 3):
            step = step_name(band, tier)
            members = [e for e in band_kanji if marked_kanji.get(e["kanji"]) == step]
            if members:
                used = [int(e.get("used_in", 0)) for e in members]
                lines.append(
                    f"  {step}: {len(members)} kanji, used_in {max(used)}..{min(used)}, "
                    f"{members[0]['kanji']} … {members[-1]['kanji']}"
                )
            rule_members = [
                r for r in band_rules if marked_rules.get(r.get("rule_id")) == step
            ]
            if rule_members:
                lines.append(
                    f"  {step}: {len(rule_members)} rules (file order), "
                    f"«{_rule_title(rule_members[0])}» … «{_rule_title(rule_members[-1])}»"
                )
    lines.append("C2: kanji 0, rules 0 (empty by the owner's decision)")
    return lines
