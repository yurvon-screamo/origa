"""Part of _format_map_check_a.py, extracted without behavior change (uwuwu#3493)."""

from __future__ import annotations
from typing import TYPE_CHECKING, Final

if TYPE_CHECKING:
    from validate_grammar_v3 import Report

FORMAT_ACTION_SIGNATURES: Final[dict[str, str]] = {
    # I-adjective / な-adjective
    "AdjectiveRemovePostfix": "",
    "AdjectiveToKunai": "くない",
    "AdjectiveToKatta": "かった",
    "AdjectiveToKunakatta": "くなかった",
    "AdjectiveToKute": "くて",
    "AdjectiveToKu": "く",
    "AdjectiveToKereba": "ければ",
    "AdjectiveToSou": "そう",
    "AdjectiveToSugiru": "すぎる",
    "AdjectiveToNa": "な",
    "AdjectiveToDe": "で",
    "AdjectiveToNara": "なら",
    "AdjectiveToSouNa": "そうな",
    "AdjectiveToNasasou": "なさそう",
    "AdjectiveToGaru": "がる",
    # Verb conjugations
    "VerbToTeForm": "て",
    "VerbToMainView": "",
    "VerbToMasu": "ます",
    "VerbToMasen": "ません",
    "VerbToMashita": "ました",
    "VerbToMasenDeshita": "ませんでした",
    "VerbToMashou": "ましょう",
    "VerbToStem": "",
    "VerbToMizenkei": "",
    "VerbToTa": "た",
    "VerbToNai": "ない",
    "VerbToTara": "たら",
    "VerbToBa": "ば",
    "VerbToPotential": "れる",
    "VerbToPassive": "れる",
    "VerbToCausative": "せる",
    "VerbToCausativePassive": "せられる",
    "VerbToImperative": "ろ",
    "VerbToVolitional": "う",
    "VerbToSou": "そう",
    "VerbToZu": "ず",
    "VerbToTai": "たい",
    "VerbToYasui": "やすい",
    "VerbToNikui": "にくい",
    "VerbToSugiru": "すぎる",
    "VerbToChau": "ちゃう",
    "VerbToToku": "とく",
    "VerbToTeru": "てる",
    "VerbToONinarimasu": "になります",
    "VerbToOKudasai": "ください",
    "VerbToOShimasu": "します",
    "VerbToNasai": "なさい",
    "VerbToKudasai": "ください",
    "VerbToIrasshai": "いらっしゃい",
    # Universal
    "RemovePostfix": "",
}


def _signature(name: str, payload: object) -> tuple[str | None, str | None]:
    """(fixed kana, error) for one action. The kana is None when the payload
    is malformed (error set) or the action is unknown to the table (error
    None — the caller reports the table rot as a WARN)."""
    if name in ("AddPostfix", "ReplacePostfix"):
        key = "postfix" if name == "AddPostfix" else "new_postfix"
        if not isinstance(payload, dict) or not isinstance(payload.get(key), str):
            return None, f"format_map {name} missing string {key!r}: {payload!r}"
        return payload[key], None
    if name in FORMAT_ACTION_SIGNATURES:
        return FORMAT_ACTION_SIGNATURES[name], None
    return None, None


def _chain_signatures(
    actions: list[object], loc: str, report: Report
) -> list[tuple[str, str]]:
    """(action_name, signature) pairs of one POS chain. A conjugation whose
    tail is rewritten by the *immediately following* ReplacePostfix (old
    postfix == its signature) contributes nothing — that is the exact
    overwrite semantics; later-but-not-adjacent replacements keep their
    contribution. Unknown action names emit a WARN."""
    signatures: list[tuple[str, str]] = []
    for idx, action in enumerate(actions):
        if not isinstance(action, dict) or len(action) != 1:
            report.error(
                loc, f"format_map action must be a single-key object: {action!r}"
            )
            continue
        ((name, payload),) = action.items()
        if not isinstance(name, str):
            report.error(loc, f"format_map action name must be a string: {name!r}")
            continue
        signature, error = _signature(name, payload)
        if error is not None:
            report.error(loc, error)
            continue
        if signature is None:
            report.warn(
                loc,
                f"format_map action {name!r} has no signature entry — "
                f"keep _format_map_check.py in sync with FormatAction",
            )
            continue
        following = actions[idx + 1] if idx + 1 < len(actions) else None
        if (
            isinstance(following, dict)
            and len(following) == 1
            and "ReplacePostfix" in following
            and isinstance(following["ReplacePostfix"], dict)
            and following["ReplacePostfix"].get("old_postfix") == signature
        ):
            continue
        signatures.append((name, signature))
    return signatures
