"""The FormatAction signature table: the fixed kana each action
contributes to the produced form. Mirrors the Rust enum
``FormatAction`` (origa/src/dictionary/grammar.rs) — keep in sync:
a variant added in Rust without an entry here emits a WARN on the
first corpus rule that uses it. Stem operations (no fixed tail) and
removals map to "" — a legal empty contribution, never a WARN."""

from __future__ import annotations

from typing import Final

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
